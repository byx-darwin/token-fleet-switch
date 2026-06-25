#!/usr/bin/env python3
"""Generate latest.json for tauri-plugin-updater.

Usage:
  python3 generate-latest-json.py

Environment variables:
  GH_TOKEN      - GitHub token for `gh` CLI (required)
  TAG_NAME      - Release tag name, e.g. "v1.1.0" (required)
  REPO          - GitHub repository, e.g. "owner/repo" (required)
"""

import json
import os
import subprocess

tag = os.environ['TAG_NAME']
repo = os.environ['REPO']
base_url = f'https://github.com/{repo}/releases/download/{tag}'

# List assets already uploaded by build-release matrix jobs
try:
    result = subprocess.run(
        ['gh', 'release', 'view', tag, '--json', 'assets', '--jq', '.assets[].name'],
        capture_output=True,
        text=True,
        check=True,
    )
    assets = [a for a in result.stdout.strip().split('\n') if a]
except subprocess.CalledProcessError:
    assets = []

# Map asset filenames to tauri-plugin-updater platform keys.
# Order matters: more-specific patterns should come first.
PLATFORM_PATTERNS: dict[str, list[str]] = {
    'darwin-x86_64': [
        '_x64.dmg',
        'x86_64.dmg',
        'x86_64-darwin',
        'x86_64-apple-darwin',
    ],
    'darwin-aarch64': [
        '_aarch64.dmg',
        '_arm64.dmg',
        'aarch64.dmg',
        'aarch64-apple-darwin',
    ],
    'linux-x86_64': [
        '.AppImage',
        'x86_64-linux',
        'x86_64-unknown-linux',
        'amd64',
    ],
    'windows-x86_64': [
        '.msi',
        '.exe',
        'x86_64-windows',
        'x86_64-pc-windows',
        'x64',
    ],
}

platforms: dict[str, dict[str, str]] = {}
for asset in assets:
    asset_lower = asset.lower()
    for plat, patterns in PLATFORM_PATTERNS.items():
        if any(p in asset_lower for p in patterns):
            if plat not in platforms:
                platforms[plat] = {
                    'signature': '',
                    'url': f'{base_url}/{asset}',
                }

# Read changelog from git-cliff output (CHANGES.md)
notes = ''
try:
    with open('CHANGES.md') as f:
        notes = f.read().strip()
except FileNotFoundError:
    pass

latest = {
    'version': tag,
    'notes': notes,
    'pub_date': subprocess.run(
        ['date', '-u', '+%Y-%m-%dT%H:%M:%SZ'],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip(),
    'platforms': platforms,
}

with open('latest.json', 'w') as f:
    json.dump(latest, f, indent=2)

print('Generated latest.json:')
print(json.dumps(latest, indent=2, ensure_ascii=False))

if not platforms:
    print('WARNING: No platform assets matched. Verify asset naming conventions.')
