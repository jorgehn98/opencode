//! The `Projects` service: a window plugin's annotations of projects.

use std::rc::Rc;

use opencode_plugin_runtime::bindings::services::projects as projects_binding;
use opencode_plugin_spec as spec;
use rune::Tx;

use super::session::owners;
use super::session_peer::{is_active_server, scoped_server_key};
use super::{HostCtx, JsResult, Val, Vmx, spec_half, with_app};
use crate::App;
use crate::settings::pages::servers::inventory::{self, Kind};

struct ProjectsService {
    vmx: Rc<Vmx>,
}

impl projects_binding::Service for ProjectsService {
    fn set_owner(&self, _ctx: &mut HostCtx<'_>, directory: String, spec: Option<spec::ProjectOwnerSpec>, server: Option<String>) -> JsResult<()> {
        // The servers this plugin may name, as `Sessions.Get` has it.
        let Some(target) = scoped_server_key(self.vmx.half.server.as_deref(), server.as_deref().filter(|s| !s.is_empty())) else { return Ok(()) };
        let plugin = self.vmx.half.id.to_string();
        let vm = (self.vmx.vm.get() != 0).then(|| self.vmx.vm.get());
        with_app("Projects.SetOwner", |app| {
            let active = crate::servers::runtime::active(app);
            let server = target.filter(|key| !is_active_server(key, active)).unwrap_or_else(|| active.clone());
            // Only a server `Servers.List` has takes a mark; clearing works after one has left it.
            let listed = |x: &inventory::Server| x.key == server && !matches!(&x.kind, Kind::Plugin(rec) if !rec.listed);
            if spec.is_some() && server != *active && !inventory::list(app).iter().any(listed) {
                return Ok(());
            }
            app.later(Box::new(move |s: &mut App, tx: &mut Tx| { tx.instant(); owners::set_project_owner(s, &plugin, vm, &server, &directory, spec); }));
            Ok(())
        })
    }
}

pub fn build(ctx: &mut HostCtx<'_>, vmx: &Rc<Vmx>, obj: Val) -> JsResult<()> {
    projects_binding::register(ctx, obj, spec_half(vmx.half.kind), Rc::new(ProjectsService { vmx: vmx.clone() }))
}
