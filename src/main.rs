use redes_proxy::{config::{Config, Mode}, proxy};
use std::{env, fs, net::TcpListener};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let config = match args.as_slice() {
        [cmd, path] if cmd == "config" => Config::parse(&fs::read_to_string(path)?)?,
        [mode, listen, upstreams] if mode == "tcp" || mode == "http" => {
            Config {
                mode: if mode == "tcp" { Mode::Tcp } else { Mode::Http },
                listen: listen.parse()?,
                upstreams: upstreams.split(',').map(str::parse).collect::<Result<_, _>>()?,
                ..Config::default()
            }
        }
        _ => return Err("uso: redes-proxy tcp|http LISTEN UPSTREAM[,UPSTREAM...] | config ARQUIVO".into()),
    };
    config.validate()?;
    let listener = TcpListener::bind(config.listen)?;
    proxy::serve(listener, config)?;
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }

}