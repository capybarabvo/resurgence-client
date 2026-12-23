# Resurgence Client

A lightweight, ad-free Minecraft launcher.

- **Instances**: each has its own Minecraft version (1.14 or newer), loader (Fabric or Vanilla), mods, worlds, Java and memory settings. Several can run at once.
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
