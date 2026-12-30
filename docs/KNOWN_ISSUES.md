# Known issues and incomplete parity

This is a development preview. Reports are welcome; test in a separate world.

## Rendering and animation

- Walking can appear too fast and jittery across several creatures (reported during actual gameplay; animation playback rates and interpolation need a controlled source comparison).
- Some held tools, swords and shields appear rotated or offset incorrectly, including a sword-and-shield mob. Track the individual held-item transforms during movement and attacks rather than assuming all equipment is aligned from static screenshots.
- Damage does not yet produce the vanilla red flash on articulated custom models. The current SDK's articulated rendering path lacks the native overlay used by vanilla living models; related Horizon API discussion: https://github.com/horizon-rust/horizon/issues/30997. The mod should adopt the native overlay if it becomes available.

## Gameplay and integration

- Colored tridents support throwing, pickup, Loyalty and Channeling in the isolated tests, but Riptide displacement differs from vanilla. Further rain, water, enchantment, and multiplayer regression testing is needed.
- Native raid enrollment/waves, mansion structure data-marker handling, some piglin brain behavior and cross-mod integrations do not yet have complete parity (raid API: https://github.com/horizon-rust/horizon/issues/31436).
- Some biome/structure spawn conditions, drops, persistence, sound, animation and combat edge cases still need more testing.
- Performance improvements are scene-specific, not a promise of equal or better FPS than the original. The current Horizon global posed-model hook has measurable CPU overhead; a scoped listener is desirable.

The sprites in this release are new creature-themed designs; they do not modify the mobs' behavior or animation.