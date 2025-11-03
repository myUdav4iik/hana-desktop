use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::Rng;
use sha2::{Digest, Sha256};

/// Generate a cryptographically secure random code verifier (43-128 characters)
pub fn generate_code_verifier() -> String {
    let random_bytes: Vec<u8> = rand::thread_rng()
        .sample_iter(rand::distributions::Standard)
        .take(32)
        .collect();

    URL_SAFE_NO_PAD.encode(random_bytes)
}

/// Generate code challenge from code verifier using SHA-256
pub fn generate_code_challenge(verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let hash = hasher.finalize();

    URL_SAFE_NO_PAD.encode(hash)
}

/// Generate random state for CSRF protection
pub fn generate_state() -> String {
    let random_bytes: Vec<u8> = rand::thread_rng()
        .sample_iter(rand::distributions::Standard)
        .take(16)
        .collect();

    hex::encode(random_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_code_verifier_length() {
        let verifier = generate_code_verifier();
        // Base64 encoding of 32 bytes should be 43 characters without padding
        assert_eq!(verifier.len(), 43);
    }

    #[test]
    fn test_code_challenge_generation() {
        let verifier = "test_verifier_123";
        let challenge = generate_code_challenge(verifier);
        // SHA-256 hash encoded in base64 should be 43 characters
        assert_eq!(challenge.len(), 43);
    }

    #[test]
    fn test_state_generation() {
        let state = generate_state();
        // 16 bytes hex encoded should be 32 characters
        assert_eq!(state.len(), 32);
    }

    #[test]
    fn test_code_verifier_uniqueness() {
        let v1 = generate_code_verifier();
        let v2 = generate_code_verifier();
        assert_ne!(v1, v2, "Code verifiers should be unique");
    }

    #[test]
    fn test_state_uniqueness() {
        let s1 = generate_state();
        let s2 = generate_state();
        assert_ne!(s1, s2, "States should be unique");
    }
}
