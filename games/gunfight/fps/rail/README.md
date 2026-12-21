# Flying Junction

Defend a moving train. Track six raiders through the gaps in a third train. Strafe to change which gap you can exploit. Right mouse scopes, left fires. X operates the bolt, even when that costs a live round. R loads one at a time; click to interrupt. Shift runs, C braces. Escape pauses.

Port from `../../crates/sim/src`: `weapon/hold.rs` spring and crouch/speed kick factors (climb only, fixed impulse); `weapon/mod.rs::rack` by-hand ejection; `tasks/mod.rs::finish` load loop, trigger cancellation and `tasks/pose.rs` right-hand bolt excursion. `../../assets/data/{people,tasks,items/weapons}.ron` supply posture, sway, recoil, damage, Osprey capacity and clocks. Rifle proportions follow `../../assets/models/bolt_scoped.ron`. New rules: infinite reserve, three hit regions rather than capsules, a vehicle instead of player health, no inventory, no voxphys. Freight is opaque at all valid target heights.

Smoke check: fire twice, observe only one round spent, X and wait for READY, X again to eject a round, R and interrupt after one insertion. Restart after the engine falls or all six go down.
