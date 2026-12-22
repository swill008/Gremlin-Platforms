// SPDX-License-Identifier: GPL-3.0-only

//! The address-space breakdown (01 S217): committed memory by kind (private, mapped files,
//! program images) and the largest files. [`Tally`] adds up regions and is plain code (tested
//! with fake regions); [`walk_address_space`] feeds it from `VirtualQuery`.

use std::collections::HashMap;
use std::ffi::c_void;

use windows::Win32::System::Memory::{
    VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_IMAGE, MEM_MAPPED, MEM_PRIVATE,
};
use windows::Win32::System::ProcessStatus::GetMappedFileNameW;
use windows::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
use windows::Win32::System::Threading::GetCurrentProcess;

use gremlin_core::trace_memory::{Breakdown, FileMemory, HeapMemory};

/// What a committed region holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Private,
    Mapped,
    Image,
}

/// One committed region of the address space.
#[derive(Clone, Copy, Debug)]
pub(super) struct Region {
    /// The start of the allocation it belongs to (its file is looked up by this).
    pub alloc_base: usize,
    pub size: u64,
    pub kind: Kind,
}

/// The file name at the end of an NT path (`\Device\HarddiskVolume3\Apps\Qt6Quick.dll`).
pub(super) fn file_name_of(nt_path: &str) -> &str {
    nt_path.rsplit(['\\', '/']).next().unwrap_or(nt_path)
}

#[derive(Default)]
pub(super) struct Tally {
    private: u64,
    mapped: u64,
    image: u64,
    regions: u32,
    files: HashMap<String, u64>,
    /// The file of each allocation, asked once.
    names: HashMap<usize, Option<String>>,
}

impl Tally {
    /// Adds one committed region. `name_of` gives the file behind an allocation (called once
    /// per allocation, and only for mapped and image regions).
    pub fn add(&mut self, region: &Region, name_of: &mut dyn FnMut(usize) -> Option<String>) {
        self.regions += 1;
        match region.kind {
            Kind::Private => {
                self.private = self.private.saturating_add(region.size);
                return;
            }
            Kind::Mapped => self.mapped = self.mapped.saturating_add(region.size),
            Kind::Image => self.image = self.image.saturating_add(region.size),
        }
        let name = self
            .names
            .entry(region.alloc_base)
            .or_insert_with(|| name_of(region.alloc_base));
        if let Some(name) = name {
            let total = self.files.entry(name.clone()).or_default();
            *total = total.saturating_add(region.size);
        }
    }

    /// The finished breakdown: the largest `top_files` files, then the heaps as given.
    pub fn finish(self, took_ms: f64, top_files: usize, heaps: Vec<HeapMemory>) -> Breakdown {
        let mut files: Vec<FileMemory> = self
            .files
            .into_iter()
            .map(|(file, committed_bytes)| FileMemory {
                file,
                committed_bytes,
            })
            .collect();
        files.sort_by(|a, b| {
            b.committed_bytes
                .cmp(&a.committed_bytes)
                .then_with(|| a.file.cmp(&b.file))
        });
        files.truncate(top_files);
        Breakdown {
            took_ms,
            private_bytes: self.private,
            mapped_bytes: self.mapped,
            image_bytes: self.image,
            committed_bytes: self
                .private
                .saturating_add(self.mapped)
                .saturating_add(self.image),
            regions: self.regions,
            files,
            heaps,
        }
    }
}

/// Walks this process's address space and adds every committed region to the tally.
pub(super) fn walk_address_space(tally: &mut Tally) {
    // SAFETY: an all-zero SYSTEM_INFO is valid; the call fills it.
    let mut info: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    // SAFETY: `info` outlives the call.
    unsafe { GetSystemInfo(&mut info) };
    let highest = info.lpMaximumApplicationAddress as usize;
    let mut address = info.lpMinimumApplicationAddress as usize;
    let mut name_of = mapped_file_name;
    while address <= highest {
        // SAFETY: an all-zero struct is valid; VirtualQuery fills it.
        let mut basic: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: querying any address of this process is allowed; `basic` outlives the call.
        let got = unsafe {
            VirtualQuery(
                Some(address as *const c_void),
                &mut basic,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if got == 0 {
            break;
        }
        if basic.State == MEM_COMMIT {
            let kind = if basic.Type == MEM_IMAGE {
                Some(Kind::Image)
            } else if basic.Type == MEM_MAPPED {
                Some(Kind::Mapped)
            } else if basic.Type == MEM_PRIVATE {
                Some(Kind::Private)
            } else {
                None
            };
            if let Some(kind) = kind {
                tally.add(
                    &Region {
                        alloc_base: basic.AllocationBase as usize,
                        size: basic.RegionSize as u64,
                        kind,
                    },
                    &mut name_of,
                );
            }
        }
        match (basic.BaseAddress as usize).checked_add(basic.RegionSize) {
            Some(next) if next > address => address = next,
            _ => break,
        }
    }
}

/// The file name behind a mapped allocation (none for shared memory with no file).
fn mapped_file_name(alloc_base: usize) -> Option<String> {
    let mut buffer = [0u16; 1024];
    // SAFETY: the pseudo handle needs no close; the buffer outlives the call.
    let len = unsafe {
        GetMappedFileNameW(
            GetCurrentProcess(),
            alloc_base as *const c_void,
            &mut buffer,
        )
    };
    if len == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buffer[..len as usize]);
    Some(file_name_of(&path).to_string())
}
