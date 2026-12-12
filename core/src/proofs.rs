//! Proofs on paper and in files, apart from the mail client itself: the codes and seals put on a printout, reading them
//! back from a scan, and checking a file signed with a certificate.
//!
//! Built only with the `proofs` feature, which is off unless a build asks for it. It brings parsers of hostile input
//! (pictures, PDF, ASN.1) and arithmetic for certificates that reading and sending mail never need.

pub mod codes;
pub mod scan;
pub mod seal;
pub mod signed;
