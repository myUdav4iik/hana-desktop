# Build Instructions for Hana Desktop

## Quick Build (Production)

Build for production (uses `https://hanassh.com` by default):

```bash
pnpm tauri build
```

The built app will be in:
- **macOS**: `src-tauri/target/release/bundle/macos/Hana.app`
- **Windows**: `src-tauri/target/release/bundle/msi/Hana.msi`
- **Linux**: `src-tauri/target/release/bundle/appimage/Hana.AppImage`

---

## Build with Custom OAuth Server

### Option 1: Build-Time Configuration (Recommended)

Set the OAuth server URL at **build time** - it gets compiled into the binary:

#### macOS/Linux:
```bash
# Development server
HANA_BASE_URI=http://localhost:3000 pnpm tauri build

# Custom server
HANA_BASE_URI=https://staging.hanassh.com pnpm tauri build

# Production (default)
pnpm tauri build  # or explicitly: HANA_BASE_URI=https://hanassh.com pnpm tauri build
```

#### Windows (PowerShell):
```powershell
# Development server
$env:HANA_BASE_URI="http://localhost:3000"; pnpm tauri build

# Custom server
$env:HANA_BASE_URI="https://staging.hanassh.com"; pnpm tauri build

# Production (default)
pnpm tauri build
```

#### Windows (CMD):
```cmd
set HANA_BASE_URI=http://localhost:3000
pnpm tauri build
```

The configuration will be **baked into the binary** - users don't need to set any environment variables.

---

### Option 2: Runtime Configuration

If you build without setting `HANA_BASE_URI`, you can still override it at runtime:

#### Build normally:
```bash
pnpm tauri build
```

#### Run with custom server:

**macOS/Linux:**
```bash
HANA_BASE_URI=http://localhost:3000 ./src-tauri/target/release/hana
```

**Windows (PowerShell):**
```powershell
$env:HANA_BASE_URI="http://localhost:3000"
.\src-tauri\target\release\hana.exe
```

---

## Development Mode

For development, you can set the environment variable before running:

#### macOS/Linux:
```bash
# Set env var
export HANA_BASE_URI=http://localhost:3000

# Run dev mode
pnpm tauri dev
```

Or in one line:
```bash
HANA_BASE_URI=http://localhost:3000 pnpm tauri dev
```

#### Windows (PowerShell):
```powershell
$env:HANA_BASE_URI="http://localhost:3000"
pnpm tauri dev
```

---

## Configuration Priority

The app checks for configuration in this order:

1. **Build-time** environment variable (set during `cargo build`)
2. **Runtime** environment variable (set when running the app)
3. **Default**: `https://hanassh.com` (production)

---

## Build Profiles

### Development Build (for testing)

```bash
# Build with dev server configured
HANA_BASE_URI=http://localhost:3000 pnpm tauri build

# The app will use:
# - Client ID: hana-desktop-dev
# - Redirect URI: hanassh-dev://callback
# - Server: http://localhost:3000
```

### Staging Build

```bash
# Build for staging environment
HANA_BASE_URI=https://staging.hanassh.com pnpm tauri build

# The app will use:
# - Client ID: hana-desktop
# - Redirect URI: hanassh://callback
# - Server: https://staging.hanassh.com
```

### Production Build

```bash
# Build for production (default)
pnpm tauri build

# The app will use:
# - Client ID: hana-desktop
# - Redirect URI: hanassh://callback
# - Server: https://hanassh.com
```

---

## Using .env File (Alternative)

You can also create a `.env` file in the project root:

```bash
# .env
HANA_BASE_URI=http://localhost:3000
```

Then build:

```bash
# Make sure to source the .env file first
source .env  # macOS/Linux
pnpm tauri build
```

Or use `dotenv-cli`:

```bash
npm install -g dotenv-cli
dotenv pnpm tauri build
```

---

## Verify Configuration

After building, you can verify which configuration was used by checking the app logs when it starts. The OAuth client will log the endpoints it's using.

---

## CI/CD Examples

### GitHub Actions

```yaml
- name: Build Tauri App
  env:
    HANA_BASE_URI: https://hanassh.com
  run: pnpm tauri build
```

### GitLab CI

```yaml
build:
  variables:
    HANA_BASE_URI: "https://hanassh.com"
  script:
    - pnpm tauri build
```

---

## Troubleshooting

### Environment variable not being used

Make sure you're setting it **before** the build command:

```bash
# ✅ Correct - variable is available during build
HANA_BASE_URI=http://localhost:3000 pnpm tauri build

# ❌ Wrong - variable is set after build
pnpm tauri build HANA_BASE_URI=http://localhost:3000
```

### Deep link scheme mismatch

The deep link scheme (`hanassh://` vs `hanassh-dev://`) is automatically selected based on the base URI:
- If base URI contains `localhost` → uses `hanassh-dev://callback`
- Otherwise → uses `hanassh://callback`

Make sure your OAuth server allows the corresponding redirect URI.

---

## Summary

**For most users:**
```bash
# Production build (default)
pnpm tauri build
```

**For developers:**
```bash
# Development build
HANA_BASE_URI=http://localhost:3000 pnpm tauri build
```

**For testing without rebuilding:**
```bash
# Build once
pnpm tauri build

# Run with different servers
HANA_BASE_URI=http://localhost:3000 ./src-tauri/target/release/hana
```
