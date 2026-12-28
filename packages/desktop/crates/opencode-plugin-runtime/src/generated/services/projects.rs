//! Typed host bindings for the `Projects` service.
//! Generated from crates/opencode-plugin-spec/contract.json by `cargo run -p opencode-plugin-spec -- --write`. Do not edit.

#![forbid(unsafe_code)]
#![allow(dead_code, unused_imports, clippy::too_many_arguments)]

use std::collections::BTreeMap;
use std::rc::Rc;

use opencode_plugin_spec as spec;
use rune_psychoscript::bridge::{HostCtx, Key, Val};
use rune_psychoscript::{Data, JsResult};

use crate::bindings::{
    Bytes, EncodeVal, Encoded, HostHandle, RecordWithRaw, TypedCompleter, arg_enum, arg_opt_enum,
    arg_opt_record, arg_opt_record_with_raw, arg_opt_str_vec, arg_opt_val, arg_record_vec,
    arg_record_with_raw, arg_rest_vals, check_method_half, check_service_half,
};
use crate::generated::records;
use crate::js::{
    arg_bool, arg_bytes, arg_decode, arg_f64, arg_i64, arg_opt_bool, arg_opt_bytes,
    arg_opt_f64, arg_opt_i64, arg_opt_str, arg_opt_u64, arg_str, arg_str_vec, arg_u64,
    arg_val, async_method, method,
};

pub const SERVICE: &str = "Projects";
pub const HALVES: &[spec::Half] = &[spec::Half::Window];
pub const SIGNALS: &[&str] = &[];
pub const KEY_SET_OWNER: Key = Key::new("SetOwner");

/// Typed host implementation trait for `Projects`.
pub trait Service: 'static {
    /// Marks the project of a folder on `server` (`ServerInfo.key`, `local` for the app's own server; by default the one the window works with at the time of the call) as owned by this plugin; the folder need not be a project yet. `hideFromList` hides it from Home's project list and the project pickers and switchers, and stops it being chosen as the last used or first project; Settings still lists it. The mark belongs to the window, is not saved, and lasts while the plugin is running. Clear it with `SetOwner(directory, undefined, server)`. A server `Servers.List` does not have takes no mark, and a remote server's plugin can only mark its own.
    fn set_owner(&self, ctx: &mut HostCtx<'_>, directory: String, spec: Option<spec::ProjectOwnerSpec>, server: Option<String>) -> JsResult<()>;
}

/// Registers all `Projects` methods on `obj` using static keys after checking `half`.
pub fn register<S: Service>(ctx: &mut HostCtx<'_>, obj: Val, half: spec::Half, svc: Rc<S>) -> JsResult<()> {
    check_service_half(SERVICE, HALVES, half)?;
    method(ctx, obj, KEY_SET_OWNER.as_str(), move |ctx, args| {
        let p0 = arg_str(ctx, args, 0)?;
        let p1 = arg_opt_record::<spec::ProjectOwnerSpec>(ctx, args, 1, "ProjectOwnerSpec")?;
        let p2 = arg_opt_str(ctx, args, 2)?;
        Ok(svc.set_owner(ctx, p0, p1, p2)?.encode_val(ctx))
    });
    Ok(())
}
