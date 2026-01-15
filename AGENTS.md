# Hana Desktop

This is a modern desktop SSH client developed in Rust (using the Tauri framework) with Svelte and TypeScript as the frontend. Hana is intended to work on macOS, Windows and Linux.

# Platform-specific notes
## macOS
On macOS, the app is intended to be distributed through a .dmg file on the `hana-ssh/hana-desktop` GitHub repository and through App Store. The frontend on Mac uses WebKit as the rendering engine.

## Windows
On Windows, the program is distributed through an .exe installer and Microsoft Store and uses Chromium (from MS Edge) as the rendering engine.

## Linux
On Linux, the program is distributed through Flatpak (Flathub) and Snap (Snapcraft), using WebKitGTK as the rendering engine. We tend to limit visual effects (like heavy transitions involving blur or transform) on Linux as the WebKitGTK platform is not very stable.

# UI Design guidelines
- Use the color palette from `src/App.css`.
- Use components from `src/components/ui`. These are made on top of BitsUI primitives (BitsUI is a Radix-inspired headless component library for Svelte).
- The design should be minimalistic and glassmorphic. Most importantly, it should be overloaded with animations.
- None of the non-core features should be intrusive. Make sure to put all of the optional features out of the foreground for the user to discover on their own.

# Ecosystem explanation
- There is currently only one client in development (this one) and a mobile equivalent planned.
- The user can sign in through **Hana Cloud** (proprietary backend).
- Hana Cloud enables Agentic AI features, cloud sync of settings, preferences, **Vaults**, **KeyStore** and collaborative features with more planned for the future.
- A Vault is an encrypted container (.hev file) that holds hosts, credentials and more isolated data. Vaults can be shared between users. Vaults can be stored in a local file, in Cloud or on a self-hosted server.
- KeyStore is an encrypted monolithic container for user's vault encryption keys. For paid users, it's backed up and synced into Cloud, encrypted with their Cloud Master Encryption Password. For paid and free users alike, the KeyStore is primarily located in the filesystem, encrypted at rest with a key generated at initial Hana setup, stored in the OS'es Credential Manager.
- Hana Community and Hana Enterprise servers are currently planned and will be introduced later. They will allow for self-hosting multiple Cloud features, i.e. vaults, collaboration, etc.
- Hana Cloud currently uses the `hanassh.com` domain.