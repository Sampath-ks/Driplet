//! `glass-broker.exe`: the liquid-glass capture + blur engine, shared by
//! every glass surface in the session. Driplet's glass client spawns it from
//! the folder that holds driplet.exe, so it must be shipped beside it.
#![windows_subsystem = "windows"]

fn main() {
    std::process::exit(liquid_glass::broker::run());
}
