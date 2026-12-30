# Dungeons Mobs - Horizon (development preview)

## 0.1.0-dev.76.1 — catalog URL correction

Same Rust source, assets, data and original external JAR SHA-512 as dev.76. The normal signed SDK packer rebuilt the WASM after the version metadata change; archive comparison found only Cargo.toml, Cargo.lock, horizon-mod.toml and mod.wasm differences. The explicit URL now uses the direct allowed official `mediafilez.forgecdn.net` CDN host already used by accepted dev.52.8, avoiding the edge host redirect. No original JAR, art or audio bundled.

Revalidated on signed Nightly 66610a2: all 23 item checks, armor/trident/ensnare smoke, Wildfire shield absorption (50 HP unchanged) and real damage (50→47 HP) with red flash. Active 48-mob 30s 120-cap benchmark: 108.15 FPS, 60.77 1% low, 6.36% CPU, 1136 MiB resident, preparation 2.34 ms; scene-specific single confirmation, comparable with earlier dev.76. No full parity claim. Compatible nightly required.

SHA-256: 11c7c0066394f2f506b73211736b27491e3a6845de4546ebcef9582e4c7696e1.


## Development preview 0.1.0-dev.76 (December 30, 2026)

Requires compatible Horizon Nightly `66610a21ef0f07dd79a9c333f58d96a10c3b4186` / game 26.4.1. This unofficial preview updates indexed retained model rendering, selected animation transitions and held equipment, and introduces the native hurt overlay for articulated models. The 32 original-to-this-port egg icons remain unchanged; the pinned external Forge resource JAR is unchanged and is not redistributed.

Validation: 110 native tests; WASM check and official package build; 23 item IDs acquired; armor, colored trident flight, ensnare release and husk attributes checked. Six representative mobs displayed damage flash and recovery; Wildfire shield absorption was confirmed before its positive HP hit. Redstone Golem/Wraith front and back checked against the previous build. In an isolated Windows 48-mob 30-second capped A/B/B/A scene, baseline dev75.4 vs dev76 averaged 106.6/106.8 FPS, 54.1/57.4 FPS 1% low, 6.21/6.06% CPU, 9.60/11.70% GPU, 1138/1107 MiB resident and 2.17/2.02 ms model preparation. GPU and background load varied; these are scene-specific results, not a universal speedup. Full original-mod, raid, multiplayer and all animation parity are not claimed. Use a disposable test world.

Package SHA-256: `889389f6eaf27cbd764889c9e533471a74a79207cc5ade8eae62c0d0f0671ded`. Built with official signed SDK and normal WASM group packer. License MIT; GeckoLib notices included. Original audio/art and JAR remain external.

## Historical project notes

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
