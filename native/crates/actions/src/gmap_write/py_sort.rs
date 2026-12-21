// SPDX-License-Identifier: GPL-3.0-only

//! CPython's `list.sort(key=..)` (Objects/listobject.c, 3.13) for float keys: the same
//! comparisons in the same order, so NaN keys (where `<` is false both ways) land where
//! the old program's saved files put them. Float keys use `<` only. Run detection, binary insertion sort,
//! powersort merge order, galloping `merge_lo` / `merge_hi` are all ported.

const MIN_GALLOP: isize = 7;

type Elem<T> = (f64, T);

struct Run {
    base: usize,
    len: usize,
    power: usize,
}

struct State<T> {
    a: Vec<Elem<T>>,
    min_gallop: isize,
    runs: Vec<Run>,
}

fn lt(x: f64, y: f64) -> bool {
    x < y
}

/// Sorts `items` by `key`, stable, with CPython's `sorted` order.
pub fn py_sort<T: Clone>(items: &mut Vec<T>, key: impl Fn(&T) -> f64) {
    let n = items.len();
    if n < 2 {
        return;
    }
    let mut st = State {
        a: items.iter().map(|i| (key(i), i.clone())).collect(),
        min_gallop: MIN_GALLOP,
        runs: Vec::new(),
    };
    let minrun = compute_minrun(n);
    let mut lo = 0;
    let mut remaining = n;
    while remaining > 0 {
        let mut run = st.count_run(lo, remaining);
        if run < minrun {
            let force = remaining.min(minrun);
            st.binarysort(lo, lo + force, lo + run);
            run = force;
        }
        st.found_new_run(run, n);
        st.runs.push(Run {
            base: lo,
            len: run,
            power: 0,
        });
        lo += run;
        remaining -= run;
    }
    while st.runs.len() > 1 {
        let mut i = st.runs.len() - 2;
        if i > 0 && st.runs[i - 1].len < st.runs[i + 1].len {
            i -= 1;
        }
        st.merge_at(i);
    }
    *items = st.a.into_iter().map(|(_, t)| t).collect();
}

fn compute_minrun(mut n: usize) -> usize {
    let mut r = 0;
    while n >= 64 {
        r |= n & 1;
        n >>= 1;
    }
    n + r
}

fn powerloop(s1: usize, n1: usize, n2: usize, n: usize) -> usize {
    let mut result = 0;
    let mut a = 2 * s1 + n1;
    let mut b = a + n1 + n2;
    loop {
        result += 1;
        if a >= n {
            a -= n;
            b -= n;
        } else if b >= n {
            break;
        }
        a <<= 1;
        b <<= 1;
    }
    result
}

impl<T: Clone> State<T> {
    fn k(&self, i: usize) -> f64 {
        self.a[i].0
    }

    /// CPython 3.13 `count_run`: the length of the run at `lo`, reversed in place when it
    /// was descending (equal elements keep their order).
    fn count_run(&mut self, lo: usize, nr: usize) -> usize {
        let mut neq = 0usize;
        let mut n = 1usize;
        while n < nr {
            if lt(self.k(lo + n), self.k(lo + n - 1)) {
                break;
            }
            n += 1;
        }
        if n == nr {
            return n;
        }
        if n > 1 {
            if lt(self.k(lo), self.k(lo + n - 1)) {
                return n;
            }
            neq = n - 1;
        }
        self.reverse_last_neq(lo, n, &mut neq);
        n += 1;
        while n < nr {
            if lt(self.k(lo + n), self.k(lo + n - 1)) {
                self.reverse_last_neq(lo, n, &mut neq);
            } else {
                if lt(self.k(lo + n - 1), self.k(lo + n)) {
                    break;
                }
                neq += 1;
            }
            n += 1;
        }
        self.reverse_last_neq(lo, n, &mut neq);
        self.a[lo..lo + n].reverse();
        while n < nr {
            if lt(self.k(lo + n), self.k(lo + n - 1)) {
                break;
            }
            n += 1;
        }
        n
    }

    fn reverse_last_neq(&mut self, lo: usize, n: usize, neq: &mut usize) {
        if *neq > 0 {
            *neq += 1;
            self.a[lo + n - *neq..lo + n].reverse();
            *neq = 0;
        }
    }

    fn binarysort(&mut self, lo: usize, hi: usize, start: usize) {
        for start in start..hi {
            let pivot = self.a[start].clone();
            let (mut l, mut r) = (lo, start);
            while l < r {
                let p = l + ((r - l) >> 1);
                if lt(pivot.0, self.k(p)) {
                    r = p;
                } else {
                    l = p + 1;
                }
            }
            self.a[l..=start].rotate_right(1);
            self.a[l] = pivot;
        }
    }

    fn found_new_run(&mut self, n2: usize, listlen: usize) {
        if let Some(last) = self.runs.last() {
            let (s1, n1) = (last.base, last.len);
            let power = powerloop(s1, n1, n2, listlen);
            while self.runs.len() > 1 && self.runs[self.runs.len() - 2].power > power {
                let i = self.runs.len() - 2;
                self.merge_at(i);
            }
            if let Some(last) = self.runs.last_mut() {
                last.power = power;
            }
        }
    }

    /// `gallop_left(key, a[base..base+n], hint)`: index relative to `base`.
    fn gallop_left(&self, key: f64, base: usize, n: usize, hint: usize) -> usize {
        let at = |i: usize| self.k(base + i);
        let (mut lastofs, mut ofs) = (0isize, 1isize);
        let (n, hint) = (n as isize, hint as isize);
        if lt(at(hint as usize), key) {
            let maxofs = n - hint;
            while ofs < maxofs {
                if lt(at((hint + ofs) as usize), key) {
                    lastofs = ofs;
                    ofs = (ofs << 1) + 1;
                } else {
                    break;
                }
            }
            ofs = ofs.min(maxofs);
            lastofs += hint;
            ofs += hint;
        } else {
            let maxofs = hint + 1;
            while ofs < maxofs {
                if lt(at((hint - ofs) as usize), key) {
                    break;
                }
                lastofs = ofs;
                ofs = (ofs << 1) + 1;
            }
            ofs = ofs.min(maxofs);
            let k = lastofs;
            lastofs = hint - ofs;
            ofs = hint - k;
        }
        lastofs += 1;
        while lastofs < ofs {
            let m = lastofs + ((ofs - lastofs) >> 1);
            if lt(at(m as usize), key) {
                lastofs = m + 1;
            } else {
                ofs = m;
            }
        }
        ofs as usize
    }

    fn gallop_right(&self, key: f64, base: usize, n: usize, hint: usize) -> usize {
        let at = |i: usize| self.k(base + i);
        let (mut lastofs, mut ofs) = (0isize, 1isize);
        let (n, hint) = (n as isize, hint as isize);
        if lt(key, at(hint as usize)) {
            let maxofs = hint + 1;
            while ofs < maxofs {
                if lt(key, at((hint - ofs) as usize)) {
                    lastofs = ofs;
                    ofs = (ofs << 1) + 1;
                } else {
                    break;
                }
            }
            ofs = ofs.min(maxofs);
            let k = lastofs;
            lastofs = hint - ofs;
            ofs = hint - k;
        } else {
            let maxofs = n - hint;
            while ofs < maxofs {
                if lt(key, at((hint + ofs) as usize)) {
                    break;
                }
                lastofs = ofs;
                ofs = (ofs << 1) + 1;
            }
            ofs = ofs.min(maxofs);
            lastofs += hint;
            ofs += hint;
        }
        lastofs += 1;
        while lastofs < ofs {
            let m = lastofs + ((ofs - lastofs) >> 1);
            if lt(key, at(m as usize)) {
                ofs = m;
            } else {
                lastofs = m + 1;
            }
        }
        ofs as usize
    }

    fn merge_at(&mut self, i: usize) {
        let (mut ssa, mut na) = (self.runs[i].base, self.runs[i].len);
        let (ssb, mut nb) = (self.runs[i + 1].base, self.runs[i + 1].len);
        self.runs[i].len = na + nb;
        self.runs.remove(i + 1);
        let k = self.gallop_right(self.k(ssb), ssa, na, 0);
        ssa += k;
        na -= k;
        if na == 0 {
            return;
        }
        nb = self.gallop_left(self.k(ssa + na - 1), ssb, nb, nb - 1);
        if nb == 0 {
            return;
        }
        if na <= nb {
            self.merge_lo(ssa, na, ssb, nb);
        } else {
            self.merge_hi(ssa, na, ssb, nb);
        }
    }

    fn merge_lo(&mut self, ssa: usize, na: usize, ssb: usize, nb: usize) {
        let temp: Vec<Elem<T>> = self.a[ssa..ssa + na].to_vec();
        let (mut ia, mut na) = (0usize, na);
        let (mut ib, mut nb) = (ssb, nb);
        let mut dest = ssa;
        self.a[dest] = self.a[ib].clone();
        dest += 1;
        ib += 1;
        nb -= 1;
        // `finish`: 0 = Succeed, 1 = CopyB
        let finish = 'outer: {
            if nb == 0 {
                break 'outer 0;
            }
            if na == 1 {
                break 'outer 1;
            }
            let mut min_gallop = self.min_gallop;
            loop {
                let (mut acount, mut bcount) = (0isize, 0isize);
                loop {
                    if lt(self.k(ib), temp[ia].0) {
                        self.a[dest] = self.a[ib].clone();
                        dest += 1;
                        ib += 1;
                        bcount += 1;
                        acount = 0;
                        nb -= 1;
                        if nb == 0 {
                            break 'outer 0;
                        }
                        if bcount >= min_gallop {
                            break;
                        }
                    } else {
                        self.a[dest] = temp[ia].clone();
                        dest += 1;
                        ia += 1;
                        acount += 1;
                        bcount = 0;
                        na -= 1;
                        if na == 1 {
                            break 'outer 1;
                        }
                        if acount >= min_gallop {
                            break;
                        }
                    }
                }
                min_gallop += 1;
                loop {
                    if min_gallop > 1 {
                        min_gallop -= 1;
                    }
                    self.min_gallop = min_gallop;
                    let k = gallop_right_in(&temp, self.k(ib), ia, na, 0);
                    acount = k as isize;
                    if k > 0 {
                        self.a[dest..dest + k].clone_from_slice(&temp[ia..ia + k]);
                        dest += k;
                        ia += k;
                        na -= k;
                        if na == 1 {
                            break 'outer 1;
                        }
                        if na == 0 {
                            break 'outer 0;
                        }
                    }
                    self.a[dest] = self.a[ib].clone();
                    dest += 1;
                    ib += 1;
                    nb -= 1;
                    if nb == 0 {
                        break 'outer 0;
                    }
                    let k = self.gallop_left(temp[ia].0, ib, nb, 0);
                    bcount = k as isize;
                    if k > 0 {
                        for j in 0..k {
                            self.a[dest + j] = self.a[ib + j].clone();
                        }
                        dest += k;
                        ib += k;
                        nb -= k;
                        if nb == 0 {
                            break 'outer 0;
                        }
                    }
                    self.a[dest] = temp[ia].clone();
                    dest += 1;
                    ia += 1;
                    na -= 1;
                    if na == 1 {
                        break 'outer 1;
                    }
                    if !(acount >= MIN_GALLOP || bcount >= MIN_GALLOP) {
                        break;
                    }
                }
                min_gallop += 1;
                self.min_gallop = min_gallop;
            }
        };
        if finish == 0 {
            self.a[dest..dest + na].clone_from_slice(&temp[ia..ia + na]);
        } else {
            for j in 0..nb {
                self.a[dest + j] = self.a[ib + j].clone();
            }
            self.a[dest + nb] = temp[ia].clone();
        }
    }

    fn merge_hi(&mut self, ssa: usize, na: usize, ssb: usize, nb: usize) {
        let temp: Vec<Elem<T>> = self.a[ssb..ssb + nb].to_vec();
        let basea = ssa;
        let mut na = na as isize;
        let mut nb = nb as isize;
        let mut dest = (ssb + nb as usize) as isize - 1;
        let mut ib = nb - 1; // index in temp
        let mut ia = (ssa as isize) + na - 1; // index in a
        self.a[dest as usize] = self.a[ia as usize].clone();
        dest -= 1;
        ia -= 1;
        na -= 1;
        // 0 = Succeed, 1 = CopyA
        let finish = 'outer: {
            if na == 0 {
                break 'outer 0;
            }
            if nb == 1 {
                break 'outer 1;
            }
            let mut min_gallop = self.min_gallop;
            loop {
                let (mut acount, mut bcount) = (0isize, 0isize);
                loop {
                    if lt(temp[ib as usize].0, self.k(ia as usize)) {
                        self.a[dest as usize] = self.a[ia as usize].clone();
                        dest -= 1;
                        ia -= 1;
                        acount += 1;
                        bcount = 0;
                        na -= 1;
                        if na == 0 {
                            break 'outer 0;
                        }
                        if acount >= min_gallop {
                            break;
                        }
                    } else {
                        self.a[dest as usize] = temp[ib as usize].clone();
                        dest -= 1;
                        ib -= 1;
                        bcount += 1;
                        acount = 0;
                        nb -= 1;
                        if nb == 1 {
                            break 'outer 1;
                        }
                        if bcount >= min_gallop {
                            break;
                        }
                    }
                }
                min_gallop += 1;
                loop {
                    if min_gallop > 1 {
                        min_gallop -= 1;
                    }
                    self.min_gallop = min_gallop;
                    let k = self.gallop_right(
                        temp[ib as usize].0,
                        basea,
                        na as usize,
                        (na - 1) as usize,
                    );
                    let k = na - k as isize;
                    acount = k;
                    if k > 0 {
                        dest -= k;
                        ia -= k;
                        for j in (1..=k).rev() {
                            self.a[(dest + j) as usize] = self.a[(ia + j) as usize].clone();
                        }
                        na -= k;
                        if na == 0 {
                            break 'outer 0;
                        }
                    }
                    self.a[dest as usize] = temp[ib as usize].clone();
                    dest -= 1;
                    ib -= 1;
                    nb -= 1;
                    if nb == 1 {
                        break 'outer 1;
                    }
                    let k = gallop_left_in(
                        &temp,
                        self.k(ia as usize),
                        0,
                        nb as usize,
                        (nb - 1) as usize,
                    );
                    let k = nb - k as isize;
                    bcount = k;
                    if k > 0 {
                        dest -= k;
                        ib -= k;
                        for j in 1..=k {
                            self.a[(dest + j) as usize] = temp[(ib + j) as usize].clone();
                        }
                        nb -= k;
                        if nb == 1 {
                            break 'outer 1;
                        }
                        if nb == 0 {
                            break 'outer 0;
                        }
                    }
                    self.a[dest as usize] = self.a[ia as usize].clone();
                    dest -= 1;
                    ia -= 1;
                    na -= 1;
                    if na == 0 {
                        break 'outer 0;
                    }
                    if !(acount >= MIN_GALLOP || bcount >= MIN_GALLOP) {
                        break;
                    }
                }
                min_gallop += 1;
                self.min_gallop = min_gallop;
            }
        };
        if finish == 0 {
            let start = (dest - (nb - 1)) as usize;
            self.a[start..start + nb as usize].clone_from_slice(&temp[..nb as usize]);
        } else {
            dest -= na;
            ia -= na;
            for j in (1..=na).rev() {
                self.a[(dest + j) as usize] = self.a[(ia + j) as usize].clone();
            }
            self.a[dest as usize] = temp[ib as usize].clone();
        }
    }
}

/// `gallop_right` over a separate slice (the merge's temporary copy).
fn gallop_right_in<T>(v: &[Elem<T>], key: f64, base: usize, n: usize, hint: usize) -> usize {
    let st = Slice { v };
    st.right(key, base, n, hint)
}

fn gallop_left_in<T>(v: &[Elem<T>], key: f64, base: usize, n: usize, hint: usize) -> usize {
    let st = Slice { v };
    st.left(key, base, n, hint)
}

struct Slice<'a, T> {
    v: &'a [Elem<T>],
}

impl<T> Slice<'_, T> {
    fn left(&self, key: f64, base: usize, n: usize, hint: usize) -> usize {
        let at = |i: usize| self.v[base + i].0;
        let (mut lastofs, mut ofs) = (0isize, 1isize);
        let (n, hint) = (n as isize, hint as isize);
        if lt(at(hint as usize), key) {
            let maxofs = n - hint;
            while ofs < maxofs {
                if lt(at((hint + ofs) as usize), key) {
                    lastofs = ofs;
                    ofs = (ofs << 1) + 1;
                } else {
                    break;
                }
            }
            ofs = ofs.min(maxofs);
            lastofs += hint;
            ofs += hint;
        } else {
            let maxofs = hint + 1;
            while ofs < maxofs {
                if lt(at((hint - ofs) as usize), key) {
                    break;
                }
                lastofs = ofs;
                ofs = (ofs << 1) + 1;
            }
            ofs = ofs.min(maxofs);
            let k = lastofs;
            lastofs = hint - ofs;
            ofs = hint - k;
        }
        lastofs += 1;
        while lastofs < ofs {
            let m = lastofs + ((ofs - lastofs) >> 1);
            if lt(at(m as usize), key) {
                lastofs = m + 1;
            } else {
                ofs = m;
            }
        }
        ofs as usize
    }

    fn right(&self, key: f64, base: usize, n: usize, hint: usize) -> usize {
        let at = |i: usize| self.v[base + i].0;
        let (mut lastofs, mut ofs) = (0isize, 1isize);
        let (n, hint) = (n as isize, hint as isize);
        if lt(key, at(hint as usize)) {
            let maxofs = hint + 1;
            while ofs < maxofs {
                if lt(key, at((hint - ofs) as usize)) {
                    lastofs = ofs;
                    ofs = (ofs << 1) + 1;
                } else {
                    break;
                }
            }
            ofs = ofs.min(maxofs);
            let k = lastofs;
            lastofs = hint - ofs;
            ofs = hint - k;
        } else {
            let maxofs = n - hint;
            while ofs < maxofs {
                if lt(key, at((hint + ofs) as usize)) {
                    break;
                }
                lastofs = ofs;
                ofs = (ofs << 1) + 1;
            }
            ofs = ofs.min(maxofs);
            lastofs += hint;
            ofs += hint;
        }
        lastofs += 1;
        while lastofs < ofs {
            let m = lastofs + ((ofs - lastofs) >> 1);
            if lt(key, at(m as usize)) {
                ofs = m;
            } else {
                lastofs = m + 1;
            }
        }
        ofs as usize
    }
}
