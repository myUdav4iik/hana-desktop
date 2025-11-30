#!/usr/bin/env bash

# Default values
ICON_PATH="${1:-./src-tauri/resources/Icon.icon}"
OUTPUT_PATH="${2:-./src-tauri/resources}"
PLIST_PATH="${3:-$OUTPUT_PATH/assetcatalog_generated_info.plist}"

# Show usage if requested
if [[ "$1" == "-h" || "$1" == "--help" ]]; then
  echo "Usage: $0 [icon_path] [output_path] [plist_path]"
  echo ""
  echo "Arguments:"
  echo "  icon_path    Path to the Icon.icon file (default: ./src-tauri/resources/Icon.icon)"
  echo "  output_path  Output directory (default: ./src-tauri/resources)"
  echo "  plist_path   Path to the generated plist file (default: \$output_path/assetcatalog_generated_info.plist)"
  exit 0
fi

actool "$ICON_PATH" --compile "$OUTPUT_PATH" \
  --output-format human-readable-text --notices --warnings --errors \
  --output-partial-info-plist "$PLIST_PATH" \
  --app-icon Icon --include-all-app-icons \
  --enable-on-demand-resources NO \
  --target-device mac \
  --minimum-deployment-target 26.0 \
  --platform macosx
