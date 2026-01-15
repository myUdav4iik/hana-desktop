# Hana Desktop Encryption & KeyStore API Integration Guide

This document describes the API endpoints and client-side logic required to implement End-to-End Encryption (E2EE) in the Hana Desktop application.

## Overview

Hana uses a hybrid encryption model:
1.  **User Identity Keypair**: Each user has an RSA-4096 keypair generated client-side. The public key is stored in plain text (for discovery), and the private key is encrypted with a key derived from the user's **Encryption Password**.
2.  **KeyStore**: A monolithic JSON blob containing sensitive data (e.g., vault keys, third-party credentials), encrypted using **AES-256-GCM** with a key derived from the Encryption Password.
3.  **Discovery**: Other users can look up a user's public key by email to perform asymmetric encryption (e.g., sharing vaults).

---

## Authentication

All endpoints require a valid OAuth2 Access Token passed in the `Authorization` header:
`Authorization: Bearer <access_token>`

---

## 1. KeyStore Management API

### Get Device/Encryption Status
**`GET /api/v1/keystore/meta`**

Returns whether the user has already set up encryption.

**Response:**
```json
{
  "has_setup": true,
  "public_key": "-----BEGIN PUBLIC KEY-----\n...",
  "has_private_key": true,
  "has_blob": true,
  "updated_at": "2023-10-27T10:00:00Z"
}
```

### Get User Keypair
**`GET /api/v1/keystore/keypair`**

Retrieves the encrypted identity keypair.

**Response:**
```json
{
  "public_key": "PEM_STRING",
  "encrypted_private_key": "BASE64_BLOB",
  "encryption_metadata": {
    "iv": "BASE64",
    "salt": "BASE64",
    "iterations": 100000,
    "version": "1.0"
  }
}
```

### Upload User Keypair
**`POST /api/v1/keystore/keypair`**

Saves the encrypted keypair and publishes the public key.

**Request Body:**
```json
{
  "public_key": "PEM_STRING",
  "encrypted_private_key": "BASE64_BLOB",
  "encryption_metadata": {
    "iv": "BASE64",
    "salt": "BASE64",
    "iterations": 100000
  }
}
```

### Get KeyStore Blob
**`GET /api/v1/keystore/blob`**

Retrieves the encrypted monolithic data storage.

**Response:**
```json
{
  "blob": "BASE64_ENCRYPTED_JSON_STRING",
  "iv": "BASE64",
  "version": "1.0"
}
```

### Update KeyStore Blob
**`POST /api/v1/keystore/blob`**

Saves the encrypted KeyStore.

**Request Body:**
```json
{
  "blob": "BASE64_ENCRYPTED_JSON_STRING",
  "iv": "BASE64"
}
```

---

## 2. Public Key Discovery

### Lookup Public Key
**`GET /api/v1/users/lookup-key?email=user@example.com`**

Rate-limited endpoint to find another user's public key.

**Response (200 OK):**
```json
{
  "user_id": "uuid",
  "email": "user@example.com",
  "public_key": "-----BEGIN PUBLIC KEY-----\n..."
}
```

**Response (404 Not Found):**
```json
{ "error": "not_found", "message": "User or public key not found" }
```

---

## 3. Encryption Password Reset Flow

If a user forgets their encryption password, they must reset it via email OTP. This results in the loss of previous encrypted data unless they have a backup.

### Step 1: Request Reset
**`POST /api/v1/encryption/reset/request`**

Initiates the OTP process.

**Response:**
```json
{ "message": "OTP sent to your email" }
```

### Step 2: Verify OTP
**`POST /api/v1/encryption/reset/verify`**

**Request Body:** `{ "otp": "123456" }`
**Response:**
```json
{
  "status": "verified",
  "reset_token": "temporary_verification_token"
}
```

### Step 3: Confirm Reset
**`POST /api/v1/encryption/reset/confirm`**

Resets the keystore and keys with the new encrypted versions. Must be called immediately after verification.

**Request Body:**
```json
{
  "reset_token": "from_step_2",
  "public_key": "NEW_PEM",
  "encrypted_private_key": "NEW_BLOB",
  "encryption_metadata": { ... },
  "blob": "NEW_INITIAL_BLOB",
  "iv": "NEW_IV"
}
```

---

## 4. Implementation Details (Desktop Client)

### Key Derivation (PBKDF2)
Standard parameters for deriving the **Master Key** from the `encryption_password`:
- **Algorithm**: `PBKDF2`
- **Hash**: `SHA-256`
- **Salt**: 16 bytes (random per user, stored in `encryption_metadata`)
- **Iterations**: `100,000`
- **Output Length**: 32 bytes (256 bits)

### Data Encryption (AES-GCM)
- **Algorithm**: `AES-256-GCM`
- **IV**: 12 bytes (unique per encryption operation)

### RSA Identity
- **Format**: RSA-OAEP / RSA-PSS
- **Key Size**: 4096 bits
- **Public Key**: Export as SPKI PEM.
- **Private Key**: Encrypt PKCS#8 DER with the derived Master Key.

### Initial Setup Flow
1. Check `GET /keystore/meta` -> `has_setup`.
2. If `false`, prompt user to choose an Encryption Password.
3. Generate RSA-4096 Keypair.
4. Derive Master Key from password.
5. Encrypt private key and initial empty KeyStore `{ "vaults": [] }`.
6. Push to `/keystore/keypair` and `/keystore/blob`.

### Unlock Flow
1. Fetch `/keystore/keypair` and `/keystore/blob`.
2. Prompt user for Encryption Password.
3. Derive Master Key using `salt` and `iterations` from `/keystore/keypair` response.
4. Decrypt private key. If decryption fails (wrong password or data integrity), show error.
5. Decrypt KeyStore blob.
6. Store keys in secure memory (not on disk in plain text).
