//! What the built program takes from the system. Source can be read past a mistake, but a function
//! the program does not even contain cannot be called.

use object::Object;

/// Parts of the names of everything that opens a connection, on Windows by library and on the
/// other systems by function.
const NETWORK: [&str; 9] = [
    "ws2_32",
    "wsock32",
    "winhttp",
    "wininet",
    "socket",
    "connect",
    "getaddrinfo",
    "sendto",
    "recvfrom",
];

fn network(bytes: &[u8]) -> Vec<String> {
    let program = object::File::parse(bytes).expect("a program");
    let imports = program.imports().expect("a list of what it takes");
    let names: Vec<String> = imports
        .map(|import| {
            let import = import.expect("one import");
            let library = String::from_utf8_lossy(import.library());
            // Windows can also take a function by its number, and then only the library has a name.
            let name = import.name().into_name().unwrap_or_default();
            format!("{library} {}", String::from_utf8_lossy(name))
        })
        .collect();
    assert!(names.len() >= 10, "only {} imports were read", names.len());
    let mut found = names;
    found.retain(|name| {
        let name = name.to_lowercase();
        NETWORK.iter().any(|part| name.contains(part))
    });
    found
}

#[test]
fn the_program_cannot_connect_to_anything() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_compare-my-files")).expect("the program");
    assert_eq!(network(&program), Vec::<String>::new());
}

/// This test itself opens a connection to its own computer, so it has what the program must not.
#[test]
fn a_program_that_can_connect_is_seen() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("its address");
    std::net::TcpStream::connect(address).expect("a connection to itself");
    let own = std::env::current_exe()
        .and_then(std::fs::read)
        .expect("this test");
    assert_ne!(network(&own), Vec::<String>::new());
}
