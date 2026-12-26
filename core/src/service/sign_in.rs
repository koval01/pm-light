//! Signing in and out, and opening the keys.

use super::{
    Address, AddressInput, AuthInfo, AuthStep, Deserialize, Error, KeySaltRow, LockedKey, Login, Method, Result,
    Service, Session, Stage, StageListener, TWO_FACTOR_TOTP, Value, Zeroizing, api, json, number, on_worker, text,
};
use crate::mail_store::StoreKey;

impl Service {
    pub async fn sign_in(&self, username: &str, password: &str) -> Result<AuthStep> {
        log::info!("signing in");
        {
            let mut login = self.login.lock();
            login.username = username.trim().to_string();
            *login.password = password.to_string();
        }
        self.attempt_login().await
    }

    pub(super) async fn attempt_login(&self) -> Result<AuthStep> {
        let (username, password) = {
            let login = self.login.lock();
            (login.username.clone(), login.password.clone())
        };
        match self.authenticate(&username, &password).await {
            Ok(true) => Ok(AuthStep::Totp),
            Ok(false) => self.after_authentication().await,
            Err(Error::Verification(challenge)) => {
                self.client.clear_verification();
                self.login.lock().challenge = Some(challenge.clone());
                Ok(AuthStep::Verify { challenge })
            }
            Err(error) => Err(error),
        }
    }

    /// Returns whether a second factor is still needed.
    pub(super) async fn authenticate(&self, username: &str, password: &str) -> Result<bool> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Info {
            version: u8,
            modulus: String,
            server_ephemeral: String,
            salt: String,
            #[serde(rename = "SRPSession")]
            srp_session: String,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Auth {
            #[serde(rename = "UID")]
            uid: String,
            access_token: String,
            refresh_token: String,
            server_proof: String,
            password_mode: u8,
            #[serde(rename = "2FA", default)]
            two_factor: Value,
        }

        let info: Info = self
            .client
            .post_unauthenticated("/auth/v4/info", json!({"Username": username, "Intent": "Proton"}))
            .await?;
        if !matches!(info.version, 3 | 4) {
            return Err(Error::other(format!(
                "Unsupported auth version {}: change the account password once in Proton to upgrade it",
                info.version
            )));
        }
        let crypto = self.crypto.clone();
        let (user, secret) = (username.to_string(), Zeroizing::new(password.to_string()));
        let details = AuthInfo {
            version: info.version,
            modulus: info.modulus,
            server_ephemeral: info.server_ephemeral,
            salt: info.salt,
        };
        let proof = on_worker(move || crypto.login_proof(&user, &secret, &details)).await?;
        let auth: Auth = self
            .client
            .post_unauthenticated(
                "/auth/v4",
                json!({
                    "Username": username,
                    "ClientEphemeral": proof.ephemeral,
                    "ClientProof": proof.proof,
                    "SRPSession": info.srp_session,
                }),
            )
            .await?;
        if auth.server_proof != proof.expected_server_proof {
            return Err(Error::other("Server proof mismatch: refusing to trust this server"));
        }
        self.client.clear_verification();
        self.client.set_session(Some(Session {
            uid: auth.uid,
            access_token: auth.access_token,
            refresh_token: auth.refresh_token,
            password_mode: auth.password_mode,
        }));
        let enabled = auth.two_factor.get("Enabled").and_then(Value::as_u64).unwrap_or(0);
        if enabled != 0 && enabled & TWO_FACTOR_TOTP == 0 {
            let _ = self.sign_out().await; // no half-open session listed on the account
            return Err(Error::other(
                "This account's second factor is a security key (FIDO2), which this client cannot do. \
                 Add an authenticator app in Proton's settings.",
            ));
        }
        Ok(enabled != 0)
    }

    /// `solved` is what Proton's embedded page handed back: the proof of this very check.
    pub async fn continue_after_verification(&self, solved: Option<(String, String)>) -> Result<AuthStep> {
        let Some(mut challenge) = self.login.lock().challenge.take() else {
            return Ok(AuthStep::Credentials);
        };
        if let Some((token, kind)) = solved {
            challenge.token = token;
            challenge.methods = vec![kind];
        }
        self.client.set_verification(&challenge);
        self.attempt_login().await.inspect_err(|_| self.cancel_login())
    }

    /// Forgets a sign-in in progress. A wrong password cannot be fixed from a later screen.
    pub fn cancel_login(&self) {
        self.client.clear_verification();
        *self.login.lock() = Login::default();
    }

    pub async fn submit_totp(&self, code: &str) -> Result<AuthStep> {
        log::info!("second factor sent");
        let digits: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        self.client.act_with(Method::POST, "/auth/v4/2fa", json!({"TwoFactorCode": digits})).await?;
        self.after_authentication().await
    }

    pub(super) async fn after_authentication(&self) -> Result<AuthStep> {
        if self.client.session().is_some_and(|s| s.password_mode == 2) {
            return Ok(AuthStep::Mailbox);
        }
        let password = self.login.lock().password.clone();
        self.unlock(&password).await
    }

    pub async fn submit_mailbox_password(&self, password: &str) -> Result<AuthStep> {
        self.unlock(password).await
    }

    pub(super) async fn fetch_key_material(&self) -> Result<(Vec<LockedKey>, Vec<Value>)> {
        let (mut user, addresses) = futures::try_join!(self.user(), self.client.get::<Value>("/core/v4/addresses"))?;
        let keys = user.get_mut("Keys").map_or(Value::Null, Value::take);
        let keys = serde_json::from_value(keys).map_err(|e| Error::other(format!("unexpected reply: {e}")))?;
        self.categories_missed.lock().organization = Some(api::may_have_organization(&user));
        let rows = addresses.get("Addresses").and_then(Value::as_array).cloned().unwrap_or_default();
        Ok((keys, rows))
    }

    pub(super) async fn unlock(&self, password: &str) -> Result<AuthStep> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Salts {
            key_salts: Vec<KeySaltRow>,
        }
        let since = self.rest.since();
        let (material, salts) =
            futures::try_join!(self.fetch_key_material(), self.client.get::<Salts>("/core/v4/keys/salts"))?;
        let crypto = self.crypto.clone();
        let (keys, rows) = material;
        let (keys_for_secret, password) = (keys.clone(), Zeroizing::new(password.to_string()));
        let secret = on_worker(move || crypto.key_secret(&password, &keys_for_secret, &salts.key_salts)).await?;
        self.open(keys, rows, Zeroizing::new(secret), None, since).await?;
        *self.login.lock() = Login::default();
        Ok(AuthStep::Ready)
    }

    /// `since` is what `Rest::since` gave when this opening began. What was locked or left for another account meanwhile
    /// is not put back: neither its keys, nor an unsealed session.
    pub(super) async fn open(
        &self,
        user_keys: Vec<LockedKey>,
        rows: Vec<Value>,
        secret: Zeroizing<Vec<u8>>,
        store_key: Option<StoreKey>,
        since: u64,
    ) -> Result<()> {
        let mut rows = rows;
        rows.sort_by_key(|row| row.get("Order").and_then(Value::as_u64).unwrap_or(0));
        let inputs = rows
            .iter()
            .map(|row| {
                let keys = row.get("Keys").cloned().unwrap_or(Value::Array(vec![]));
                Ok(AddressInput {
                    id: text(row, "ID"),
                    keys: serde_json::from_value(keys).map_err(|e| Error::other(e.to_string()))?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let crypto = self.crypto.clone();
        let opening = secret.clone();
        on_worker(move || crypto.unlock(user_keys, inputs, &opening)).await?;
        // Held to the end, so that nothing is let go of between the look and the writing.
        let _nothing_let_go_meanwhile = self.rest.saving.lock();
        if !self.rest.still(since) {
            self.crypto.forget_keys();
            return Err(Error::Cancelled);
        }
        let session = self.client.session().ok_or_else(|| Error::other("The session ended"))?;
        *self.addresses.write() = rows
            .iter()
            .map(|row| Address {
                id: text(row, "ID"),
                email: text(row, "Email"),
                display_name: text(row, "DisplayName"),
                signature: text(row, "Signature"),
                can_send: number(row, "Status") == 1 && number(row, "Send") == 1,
            })
            .collect();
        *self.key_secret.lock() = Some(secret);
        if store_key.is_some() {
            *self.store_key.lock() = store_key;
        }
        self.open_mail_store();
        self.keep(&session);
        Ok(())
    }

    pub fn on_stage(&self, listener: StageListener) {
        *self.stage_listener.lock() = Some(listener);
    }

    pub(super) fn reach(&self, stage: Stage) {
        log::info!("start: {stage:?}");
        if let Some(listener) = self.stage_listener.lock().as_ref() {
            listener(stage);
        }
    }

    pub async fn sign_out(&self) -> Result<()> {
        // The server would refuse the sign-out anyway; the session on this machine must not go either.
        if self.client.changes_forbidden() {
            log::info!("signing out refused, a check changes nothing");
            return Err(Error::RefusedInCheck);
        }
        log::info!("signing out");
        self.client.set_leaving(true);
        let result = self.client.act(Method::DELETE, "/auth/v4").await;
        self.client.set_session(None);
        self.client.set_leaving(false);
        result
    }
}
