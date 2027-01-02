// Copyright 2020-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use objc2_foundation::NSObject;
use std::ffi::{CString, c_char};

use crate::{Error, proxy::ProxyEndpoint};

#[allow(non_camel_case_types)]
pub type nw_endpoint_t = *mut NSObject;
#[allow(non_camel_case_types)]
pub type nw_protocol_options_t = *mut NSObject;
#[allow(non_camel_case_types)]
pub type nw_proxy_config_t = *mut NSObject;

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
  fn nw_endpoint_create_host(host: *const c_char, port: *const c_char) -> nw_endpoint_t;
  pub fn nw_proxy_config_create_socksv5(proxy_endpoint: nw_endpoint_t) -> nw_proxy_config_t;
  pub fn nw_proxy_config_create_http_connect(
    proxy_endpoint: nw_endpoint_t,
    proxy_tls_options: nw_protocol_options_t,
  ) -> nw_proxy_config_t;
  fn nw_proxy_config_set_username_and_password(
    proxy_config: nw_proxy_config_t,
    username: *const c_char,
    password: *const c_char,
  );
}

/// PATCHED: the name and the password the proxy asks for.
pub fn log_in(config: nw_proxy_config_t, login: Option<(String, String)>) -> Result<(), Error> {
  let Some((name, password)) = login else { return Ok(()) };
  let name = CString::new(name).map_err(|_| Error::ProxyEndpointCreationFailed)?;
  let password = CString::new(password).map_err(|_| Error::ProxyEndpointCreationFailed)?;
  unsafe { nw_proxy_config_set_username_and_password(config, name.as_ptr(), password.as_ptr()) };
  Ok(())
}

impl TryFrom<ProxyEndpoint> for nw_endpoint_t {
  type Error = Error;
  fn try_from(endpoint: ProxyEndpoint) -> Result<Self, Error> {
    unsafe {
      let endpoint_host =
        CString::new(endpoint.host).map_err(|_| Error::ProxyEndpointCreationFailed)?;
      let endpoint_port =
        CString::new(endpoint.port).map_err(|_| Error::ProxyEndpointCreationFailed)?;
      let endpoint = nw_endpoint_create_host(endpoint_host.as_ptr(), endpoint_port.as_ptr());

      if endpoint.is_null() {
        Err(Error::ProxyEndpointCreationFailed)
      } else {
        Ok(endpoint)
      }
    }
  }
}
