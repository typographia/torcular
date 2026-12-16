//! Document signing through the writer's incremental path.

use torcular_syntax::{EngineError, ErrorKind};
use torcular_write::sign::{sign as sign_document, SignOptions, SigningKey};

use crate::Document;

/// What to sign with and what to record in the signature dictionary.
#[derive(Clone, Debug, Default)]
pub struct SignRequest {
    /// PKCS#8 PEM private key.
    pub key_pkcs8_pem: String,
    /// PEM encoded signer certificate (`None` uses the key's embedded one).
    pub cert_pem: Option<String>,
    pub reason: Option<String>,
    pub location: Option<String>,
    pub contact: Option<String>,
    /// Name of an existing signature field to fill.
    pub field: Option<String>,
    /// Rectangle for a newly created field; `None` creates a hidden field.
    pub rect: Option<[f64; 4]>,
    /// Name of the new field and `/Name` in the signature dictionary.
    pub name: Option<String>,
}

impl Document {
    /// Signs the document (PAdES-Basic, incremental) and returns the signed bytes.
    pub fn sign(&self, request: &SignRequest) -> Result<Vec<u8>, EngineError> {
        let key = SigningKey::from_pkcs8_pem(&request.key_pkcs8_pem).map_err(|error| {
            EngineError::new(ErrorKind::InvalidInput)
                .with_context("signing key")
                .with_detail(error.to_string())
        })?;
        let options = SignOptions {
            reason: request.reason.clone(),
            location: request.location.clone(),
            contact: request.contact.clone(),
            field: request.field.clone(),
            rect: request.rect,
            name: request.name.clone(),
            cert_pem: request.cert_pem.clone(),
        };
        sign_document(self.bytes()?, &key, &options).map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("sign")
                .with_detail(error.to_string())
        })
    }
}
