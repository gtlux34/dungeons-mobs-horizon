# Dungeons Mobs - Horizon (development preview)

Independent, unofficial Horizon port of [Dungeons Mobs 4.0.8-beta](https://github.com/Infamous-Misadventures/Dungeons-Mobs) (Minecraft 1.19.2). This is **not a complete port**. Original project by Infamous Misadventures and Patrigan; Horizon port by Gt La.

## Preview 0.1.0-dev.52.3

- 32 creature spawn eggs with individually designed, vanilla-inspired pixel art; 99 items in the dedicated creative tab.
- Core behavior exercised for all 57 registered original entity types (the 32 egg types and 25 auxiliary types). Individual AI, effects and parity still require further work.
- Equipment, shields, tridents, armor, artifact staffs, natural spawning and distinct enemy groups, including Redstone Golem, Royal Guard, Iceologer, Wildfire and Enderlings.
- English and Brazilian Portuguese localization. Retained animated model rendering; sandboxed WebAssembly package.

Built against Horizon SDK `fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6` (Nightly 2026-12-29, game 26.4.1). Use a separate test world; the port has not completed gameplay, visual, multiplayer or performance parity.

## Known issues

See [Known issues](docs/KNOWN_ISSUES.md) and [port matrix](docs/PORT_MATRIX.md). Walking animations can look too fast or jittery; some held weapons and shields need alignment; the vanilla damage flash is not yet available on our articulated models. The development preview is useful for feedback, not a finished replacement for the original mod.

## Build

Use Horizon's official exact-build SDK tooling (`cargo horizon-mod`, https://github.com/horizon-rust/horizon-mod-template). The Cargo manifest pins the SDK revision and expects its installed SDK checkout at `.horizon/sdk/api-fbf`. Build a WebAssembly `.hmod` for the pinned game build. The distribution manifest declares the original, separately acquired Dungeons Mobs resource JAR by SHA-512; do not bundle it into the package or source checkout.

## License and credits

MIT source license. Original artwork, audio and Minecraft Dungeons intellectual property remain with their respective owners and are referenced externally through the pinned original JAR, not redistributed here. The 32 individual spawn egg sprite designs and catalog icon are new assets created for this port. See [NOTICE](NOTICE) and [GeckoLib attribution](docs/GECKOLIB_LICENSE.txt).
> **Resource download correction (0.1.0-dev.52.4):** the package carries the exact CurseForge CDN URL and SHA-512 for the original resource JAR. Its code and assets are byte-identical to the tested 0.1.0-dev.52.3 package. The currently published Nightly fbf1ec3 does not accept the new `[[jar]].url` field; use the tested 52.3 package with the exact original JAR placed in the Horizon jars directory until a compatible Nightly is published. The current catalog checker supports the field. The catalog PR is held for a compatible public game build.