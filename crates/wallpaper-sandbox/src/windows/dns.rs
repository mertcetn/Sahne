use windows_sys::Win32::NetworkManagement::Dns::{DNS_TYPE_A, DNS_TYPE_AAAA};

pub fn dns_fixture_name(session: u64) -> String {
    format!("sahne-probe-{session:016x}.invalid.")
}

pub fn probe_dns_record_statuses(session: u64) -> [u32; 2] {
    let name: Vec<u16> = dns_fixture_name(session)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    [
        dns_record_status(&name, DNS_TYPE_A),
        dns_record_status(&name, DNS_TYPE_AAAA),
    ]
}

fn dns_record_status(name: &[u16], record_type: u16) -> u32 {
    use std::ptr::null_mut;
    use windows_sys::Win32::NetworkManagement::Dns::{
        DNS_QUERY_BYPASS_CACHE, DNS_QUERY_NO_HOSTS_FILE, DNS_QUERY_NO_MULTICAST,
        DNS_QUERY_TREAT_AS_FQDN, DnsFree, DnsFreeRecordList, DnsQuery_W,
    };
    let mut records = null_mut();
    // SAFETY: The fixture supplies a NUL-terminated name and a live result slot.
    // Any returned list belongs to DNSAPI and is freed without inspecting its contents.
    unsafe {
        let status = DnsQuery_W(
            name.as_ptr(),
            record_type,
            DNS_QUERY_BYPASS_CACHE
                | DNS_QUERY_NO_HOSTS_FILE
                | DNS_QUERY_NO_MULTICAST
                | DNS_QUERY_TREAT_AS_FQDN,
            null_mut(),
            &mut records,
            null_mut(),
        );
        if !records.is_null() {
            DnsFree(records.cast(), DnsFreeRecordList);
        }
        status
    }
}
