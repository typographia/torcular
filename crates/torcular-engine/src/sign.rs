//! Document signing through the writer's incremental path.

use torcular_syntax::{EngineError, ErrorKind};
use torcular_write::sign::{
    sign as sign_document, sign_with_timestamp, SignOptions, SigningKey,
};

use crate::Document;

/// What to sign with and what to record in the signature dictionary.
#[derive(Clone, Debug, Default)]
pub struct SignRequest {
    /// PKCS#8 PEM private key.
    pub key_pkcs8_pem: String,
    /// PEM encoded signer certificate (`None` uses the key's embedded one).
    pub cert_pem: Option<String>,
    /// Additional certificate-chain PEM entries embedded in the CMS.
    pub chain_pem: Vec<String>,
    pub reason: Option<String>,
    pub location: Option<String>,
    pub contact: Option<String>,
    /// Name of an existing signature field to fill.
    pub field: Option<String>,
    /// Rectangle for a newly created field; `None` creates a hidden field.
    pub rect: Option<[f64; 4]>,
    /// Name of the new field and `/Name` in the signature dictionary.
    pub name: Option<String>,
    /// PAdES B-T: PKCS#8 PEM key of the local timestamp authority.
    pub tsa_key_pkcs8_pem: Option<String>,
    /// PAdES B-T: PEM certificate of the local timestamp authority.
    pub tsa_cert_pem: Option<String>,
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
            chain_pem: request.chain_pem.clone(),
        };
        let signed = match (&request.tsa_key_pkcs8_pem, &request.tsa_cert_pem) {
            (Some(tsa_key), Some(tsa_cert)) => {
                let tsa_key = SigningKey::from_pkcs8_pem(tsa_key).map_err(|error| {
                    EngineError::new(ErrorKind::InvalidInput)
                        .with_context("timestamp signing key")
                        .with_detail(error.to_string())
                })?;
                sign_with_timestamp(self.bytes()?, &key, &options, &tsa_key, tsa_cert)
            }
            (None, None) => sign_document(self.bytes()?, &key, &options),
            _ => {
                return Err(EngineError::new(ErrorKind::InvalidInput)
                    .with_context("timestamp signing")
                    .with_detail("both TSA key and certificate are required"));
            }
        };
        signed.map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("sign")
                .with_detail(error.to_string())
        })
    }

    /// Embeds host-supplied validation data in the catalog `/DSS` (plus a
    /// `/VRI` entry for the last signature) as an incremental update.
    pub fn embed_validation_data(
        &self,
        data: &torcular_write::sign::ValidationData,
    ) -> Result<Vec<u8>, EngineError> {
        torcular_write::sign::embed_validation_data(self.bytes()?, data).map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("embed_validation_data")
                .with_detail(error.to_string())
        })
    }

    /// Appends a PAdES document timestamp (`ETSI.RFC3161`) signed by the
    /// supplied local TSA key/certificate as an incremental update.
    pub fn add_document_timestamp(
        &self,
        tsa_key_pkcs8_pem: &str,
        tsa_cert_pem: &str,
    ) -> Result<Vec<u8>, EngineError> {
        let key = SigningKey::from_pkcs8_pem(tsa_key_pkcs8_pem).map_err(|error| {
            EngineError::new(ErrorKind::InvalidInput)
                .with_context("timestamp signing key")
                .with_detail(error.to_string())
        })?;
        torcular_write::sign::add_document_timestamp(self.bytes()?, &key, tsa_cert_pem)
            .map_err(|error| {
                EngineError::new(ErrorKind::Edit)
                    .with_context("add_document_timestamp")
                    .with_detail(error.to_string())
            })
    }
}
