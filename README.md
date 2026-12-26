# Resurgence Client

A lightweight, ad-free Minecraft launcher.

- **Instances**: each has its own Minecraft version (1.14 or newer), loader (Resurgence Client, Fabric or Vanilla), mods, worlds, Java and memory settings. Several can run at once.
- **Resurgence Client**: its own kind of instance. The jar and Fabric API are fetched at launch, kept outside the mods folder and never listed as mods. Versions come from the releases of [resurgence-mod](https://github.com/capybarabvo/resurgence-mod): attach a file named `resurgence-client-<version>+<minecraft>.jar` (for example `resurgence-client-1.0.0+1.21.11.jar`) and that Minecraft version shows up by itself.
- **Updates**: the launcher looks for a new version of itself and of Resurgence Client at startup and every three hours. The round arrow in the title bar shows a dot when there is one. Launcher releases need a tag like `v0.2.0` and a `-setup.exe` file.
- **Accounts**: add several Microsoft accounts, switch from the sidebar, or tie one to an instance.
- **Appearance**: Glass or Blocks style, light, dark or system mode, your own colors, presets, theme files to share, high contrast and reduced motion. Themes live in `src/themes.css`.
- **Discover**: mods, resource packs and modpacks from Modrinth (mods and packs from CurseForge too), with dependencies and one-click updates.
- **Java**: the version each game needs is found or downloaded automatically (64-bit Windows).

## Run
    npm install
    npm run tauri dev

Development builds use a throwaway data folder if `RESURGENCE_DATA_DIR` is set.

## Test
    npm run typecheck
    npm run build
    cd src-tauri && cargo test
