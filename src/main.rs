use redes_proxy::{config::{Config, Mode}, proxy};
use std::{env, fs, net::TcpListener};

#[cfg(unix)]
mod shutdown {
    use std::{
        ffi::{c_int, c_void},
        io,
        sync::atomic::{AtomicBool, Ordering},
    };

    const SIGINT: c_int = 2;
    const SIGTERM: c_int = 15;
    const SIG_ERR: usize = usize::MAX;
    pub static REQUESTED: AtomicBool = AtomicBool::new(false);

    extern "C" {
        fn signal(number: c_int, handler: extern "C" fn(c_int)) -> *mut c_void;
    }

    extern "C" fn request_shutdown(_: c_int) {
        REQUESTED.store(true, Ordering::Relaxed);
    }

    pub fn install() -> io::Result<()> {
        for number in [SIGINT, SIGTERM] {
            // SAFETY: os sinais são válidos e o handler só faz uma escrita atômica.
            if unsafe { signal(number, request_shutdown) } as usize == SIG_ERR {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }
}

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
    #[cfg(unix)]
    shutdown::install()?;

    let listener = TcpListener::bind(config.listen)?;
    #[cfg(unix)]
    proxy::serve_until(listener, config, &shutdown::REQUESTED)?;
    #[cfg(not(unix))]
    proxy::serve(listener, config)?;
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }

}
