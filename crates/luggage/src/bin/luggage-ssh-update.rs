// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A fixed OpenSSH command for locally configured updaters: one policy, or
//! a directory of allowlisted product policies dispatched on the product the
//! client names (Graphshell long-runs D38).

use std::{error::Error, io, path::PathBuf};

const USAGE: &str = "usage: luggage-ssh-update /path/to/policy.json\n       \
    luggage-ssh-update --policies /path/to/products.d --default PRODUCT";

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let policy = match args.as_slice() {
        [policy] => PathBuf::from(policy),
        [flag, policies, default_flag, default]
            if flag == "--policies" && default_flag == "--default" =>
        {
            let requested = std::env::var_os(luggage::ssh::PRODUCT_REQUEST_ENV)
                .map(|request| request.into_string())
                .transpose()
                .map_err(|_| "the requested product is not UTF-8")?;
            let default = default.to_str().ok_or(USAGE)?;
            luggage::ssh::select_policy(&PathBuf::from(policies), default, requested.as_deref())?
        }
        _ => return Err(USAGE.into()),
    };
    if !policy.is_absolute() {
        return Err(USAGE.into());
    }
    println!("{}", luggage::ssh::serve(&policy, io::stdin().lock())?);
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("luggage-ssh-update: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
