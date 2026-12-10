# ADR-006: LAN discovery with mDNS / DNS-SD

Status: Accepted

## Context

People should find their devices without typing addresses.

## Problem

A cloud directory adds a server, accounts and privacy concerns.

## Considered alternatives

- Cloud registry.
- UDP broadcast.
- mDNS / DNS-SD.

## Decision

Advertise `_cdrp._udp.local.` with TXT keys `name`, `os`, `fp`, `v` using `mdns-sd`. iOS browses with Apple's NWBrowser, which works without the multicast entitlement.

## Consequences

Zero configuration on one subnet. Does not cross routers; manual address entry stays available.

## Security implications

Discovery data is untrusted: identity is proven only by the TLS handshake and pinned fingerprints.
