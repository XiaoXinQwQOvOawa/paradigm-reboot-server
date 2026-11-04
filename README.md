<h1 align="center">
  Paradih, the super real paradigm server
  <img src=".github/images/logo.jpg" alt="Logo" height="30">
</h1>

## Overview

Paradih is an implementation of Paradigm: Reboot's server, aiming to replicate as much of the game functionalities as possible.

## Features

It currently supports:
- **User**: registration, login
- **Gameplay**: play submission, rating calculation, shop purchase, cross decode, etc.

## Work in Progress
- Ranking
- ...

## Setup

### Prerequisites
- Node.js (v18+ recommended)
- MySQL 8.0
- A Resend account (optional; without an API key the server logs verification codes)

### Installation
1. Clone the repository
   ```bash
   git clone https://github.com/ariidesu/Paradih.git
   cd Paradih
   ```

2. Install dependencies
   ```bash
   npm install
   ```

3. Configure environment variables
   ```bash
   cp .env.template .env
   # Fill MySQL credentials, RESEND_API_KEY/RESEND_FROM and AES keys.
   # The server creates the database/tables on startup; schema.sql is also provided.
   ```

4. Start the server
   ```bash
   npm run build && npm run start
   ```

## Deployment

The repository also contains the 4.12.1 client patch and deployment notes:

- `scripts/patch_client.py` — repoint an APK at a custom API/battle server.
- `scripts/patch_loose_files.py` — same rewrites for an already-extracted
  `global-metadata.dat` / `libil2cpp.so` pair when the APK is unavailable.
- `scripts/patch_ipa.py` — repoint a decrypted iOS IPA at a custom API/battle
  server: rewrites the metadata literals, NOPs the two `OTP.Get` calls in
  `UnityFramework`, strips the invalidated code signature and adds an ATS
  exception when plain `http://` bases are used. The output IPA is unsigned
  and must be re-signed (Sideloadly, AltStore, TrollStore, eSign, ldid) before
  installing.
- `scripts/prepare_hotassets.py` — turn the phone's `files/assetpacks` folder
  into a static hot-asset root.
- `scripts/migrate_uid_registration_order.sql` — one-off migration for databases
  created before UIDs became global registration-order numbers.
- `schema.sql` — MySQL 8.0 schema (also created automatically).

## Website

The `public/` directory contains a standalone PHP 8 user center for this server:

- Registration (email code + invite), login and password reset
- Player dashboard, account settings, AC / DP / NAVI editing and QQ avatar
- Rating leaderboard, single-chart leaderboard, public player profiles and Rating history
- Site notifications and an admin panel (users, invites, notifications, player tools, system)

It connects directly to the same MySQL database as the Node server; no extra API is required.
See [`public/README.md`](public/README.md) for configuration and deployment. The site is
served from `public/` and is not part of `npm run build`.

## Disclaimer

This project is not affiliated with TunerGames.
