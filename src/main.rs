use clap::Parser;
use std::io;
use std::io::ErrorKind;
use std::net::ToSocketAddrs;
use std::sync::Arc;
use std::time::Duration;

/// Argument parser
#[derive(Parser)]
struct Cli {
    address: String,
}

/// Reads the ~/.ssh/config file to resolve for custom host names.
///
/// The config file is parsed and the hosts are matched to their host names.
///
/// Returns a tuple of two string vectors, the hosts and the host names.
fn get_ssh_config() -> (Vec<String>, Vec<String>) {
    let path = dirs::home_dir()
        .expect("Could not determine the home directory.")
        .join(".ssh")
        .join("config");

    let mut names: Vec<String> = Vec::new();
    let mut ips: Vec<String> = Vec::new();

    let tokens: Vec<String> = match std::fs::read_to_string(&path) {
        Ok(config) => config.split_whitespace().map(String::from).collect(),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            eprintln!("No SSH config found at {}", path.display());
            Vec::new()
        }
        Err(error) => {
            eprintln!("Could not read {}: {error}", path.display());
            Vec::new()
        }
    };

    let mut idx: usize = 0;
    while idx < tokens.len() {
        if tokens[idx] == "Host" {
            names.push(tokens[idx + 1].clone());
            idx += 2;
            let mut found = false;
            let mut jdx: usize = idx;
            'inner_loop: while jdx < tokens.len() {
                if tokens[jdx] == "HostName" {
                    ips.push(tokens[jdx + 1].clone());
                    found = true;
                    break 'inner_loop;
                } else if tokens[jdx] == "Host" {
                    break 'inner_loop;
                }
                jdx += 1;
            }
            if !found {
                names.pop();
            }
        }
        idx += 1;
    }
    (names, ips)
}

/// Sends one ICMP echo request to `host` and prints the outcome.
///
/// The hostname is resolved before sending the request.
/// The request has a one-second timeout and contains a four-byte payload.
///
/// Ping failures are printed to standard error rather than returned.
///
/// # Arguments
///
/// * `host` - A hostname or numeric IP address to ping.
///
/// # Errors
///
/// Returns an error if name resolution fails or if `host` resolves to no
/// addresses.
fn ping(host: &str) -> std::io::Result<()> {
    let addr = (host, 0)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Host resolved to no addresses"))?
        .ip();
    let data = [1, 2, 3, 4];
    let data_arc = Arc::new(&data[..]);
    let timeout = Duration::from_secs(1);
    let options = ping_rs::PingOptions {
        ttl: 128,
        dont_fragment: true,
    };
    let future = ping_rs::send_ping_async(&addr, timeout, data_arc, Some(&options));
    let result = futures::executor::block_on(future);
    match result {
        Ok(reply) => println!(
            "Reply from {}: bytes={} time={}ms TTL={}",
            reply.address,
            data.len(),
            reply.rtt,
            options.ttl
        ),
        Err(e) => println!("{:?}", e),
    }
    Ok(())
}

/// Gets the host from the command line arguments and pings it
///
/// Returns an error if name resolution fails or if the input host
/// resolves to no addresses.
fn main() -> std::io::Result<()> {
    let args = Cli::parse();
    let mut addr: &str = &args.address;
    let (names, ips): (Vec<String>, Vec<String>) = get_ssh_config();
    for (i, name) in names.iter().enumerate() {
        if addr == name {
            addr = &ips[i];
            break;
        }
    }
    loop {
        ping(addr)?;
        std::thread::sleep(Duration::from_secs(1));
    }
}
