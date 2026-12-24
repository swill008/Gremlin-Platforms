# Fix round questions, 2026-12-24 ~13:50 (pc-lead), answered by the user: "approved" (all four as recommended)

1. **a)** When two controls feed one Smart Toggle, the Smart Toggle box holds its output, so either control's switch-off
   lets go (16 S11). 06 S191's last clause becomes "counts for the box that holds it (a Smart Toggle)"; 06 S193 the same.
   Fix at the engine's hold source (wiring/context.rs hold_source, wiring/graph.rs Walk), with a test on the real Map to
   vJoy + Smart Toggle. (FIX-LIST item 12, V-1; SCOUT-TOGGLE.)
2. **a)** A box's later timer send (Tempo's pulse release and long press, an exclusive Double Tap's single tap, Axis
   Delta's pulse release) gets its own record, as a Wait's later send already does, and the editor adds it to the tap's
   lights; 06 S196 and 16 S107 get one line each. (FIX-LIST item 13, V-2.)
3. **a)** The Update your files window's height follows its content. (FIX-LIST item 11, C-2.)
4. **a)** Stage 1 stays as specified (no state words on a lit Smart Toggle or Map to vJoy); "state words on lit memory and
   output boxes" goes to the New features batch (to-do 264), built only on the user's word. (FIX-LIST item 14, V-3.)
