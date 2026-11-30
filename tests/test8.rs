use redes_proxy::{config::Config, balance::Algorithm, logging::*};
use std::time::Duration;
#[test]
fn configuration_from_example_and_validation() {
    let c=Config::parse(include_str!("../proxy.conf")).unwrap(); c.validate().unwrap();
    assert_eq!(c.upstreams.len(),3); assert_eq!(c.workers,8); assert_eq!(c.algorithm,Algorithm::RoundRobin);
    let mut bad=c; bad.workers=0; assert!(bad.validate().is_err());
    assert!(Config::parse("workers=abc").is_err());
    assert!(Config::parse("algorithm=least_connections\n").unwrap().algorithm == Algorithm::LeastConnections);
}
#[test]
fn safe_access_log() {
    let mut out=Vec::new();
    write_access_log(&mut out,&AccessLog { method:"GET",target:"/files/x?token=SECRET",upstream:Some("127.0.0.1:9001".parse().unwrap()),status:Some(200),elapsed:Duration::from_millis(17),bytes_sent:123,error:None }).unwrap();
    let s=String::from_utf8(out).unwrap();
    for key in ["GET","/files/x","127.0.0.1:9001","200","123"] { assert!(s.contains(key),"{s}"); }
    assert!(!s.contains("SECRET"));
}
