use mike_ui::harness::{self, Harness};
use mike_ui::shell::{self, WindowOptions};

pub fn main() {
    let harness = harness::enable();
    shell::run(crate::identity(), WindowOptions::default(), |proxy| {
        let mut application = crate::Application::new(proxy);
        stage(&mut application, harness);
        application
    });
}

fn stage(_application: &mut crate::Application, harness: &Harness) {
    match harness.state.as_str() {
        "home" => {}
        other => panic!("no harness state named {other}"),
    }
}
