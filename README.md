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

- [CLIENT_PATCH.md](CLIENT_PATCH.md) — port/domain mapping, client APK, MySQL,
  Resend, external hot-asset hosting and the Android app-data folder layout.
- `scripts/patch_client.py` — repoint an APK at a custom API/battle server.
- `scripts/prepare_hotassets.py` — turn the phone's `files/assetpacks` folder
  into a static hot-asset root.
- `schema.sql` — MySQL 8.0 schema (also created automatically).

## Disclaimer

This project is not affiliated with TunerGames.
