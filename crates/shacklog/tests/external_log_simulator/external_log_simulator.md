# The ExternalLog simulator

An external log on the shack's PC, in the test's own process. It receives what the shack log's externalLogMessages
connection sends over UDP. It records and never judges.

## What it imitates

The UDP end of an external log: a socket at a unicast address or in a multicast group, which takes each datagram and can
answer the sender.

| What | Source |
|---|---|
| the connection | `WsjtRustShackLog::ExternalLogLink`, `'CL-040-01'` |
| the addresses, unicast and multicast, and the interface | `WsjtRustSettings::UDPTarget` |
| the carrier | `WsjtRustCarriers::UDP` |
| what the PC reports beside a datagram | Winsock: `WSARecvMsg` with `IP_PKTINFO`, `IP_RECVTTL`, `IPV6_PKTINFO` and `IPV6_HOPLIMIT` |

## Where it differs on purpose

- It reads and builds no message of the WSJT-X UDP protocol: a test gives it the bytes to send.
- It answers only on the test's command.
- It binds a port that the PC chooses, never the port of a real external log. No other socket of the PC receives there
  unless it shares the port on purpose.
- It keeps nothing outside the test's process.

## How a test uses it

`ExternalLogSimulator::start(listening)` binds, joins the group and starts to receive:

| `Listening` | Bound to | Group joined |
|---|---|---|
| `Unicast` | 127.0.0.1 | none |
| `MulticastV4` with `interface` | the interface's address | on that interface |
| `MulticastV4` without | 0.0.0.0 | where the system chooses |
| `MulticastV6` with `interface_index` | `::` | on the interface of that index |
| `MulticastV6` without | `::` | where the system chooses |

A start whose bind or join fails returns the PC's error, which names why.

| Call | What it gives |
|---|---|
| `address`, `port` | what a UDPTarget names to reach it: 127.0.0.1 or the group, and its port |
| `received` | every datagram recorded until now, in the order of arrival |
| `wait_for(count, within)` | every datagram recorded, once `count` have arrived or `within` has passed, whichever is first |
| `send_to_last_source(bytes)` | sends the bytes as one datagram from its own port to the source of the last datagram; an error of the kind `NotFound` where none was recorded, else the PC's error where the send fails |
| `receive_errors` | the errors of the receiving so far, in the PC's words; it goes on receiving after one |
| `loopback_v6_index` | the index of the PC's loopback interface |

A thread records each datagram from the start until the simulator is dropped: its bytes, its source, and, where the PC
reports them, its destination address, the index of the interface it arrived on and its TTL or hop limit. The drop
waits for the thread and frees the port.

A test that must stay on the PC sends through the loopback interface: for IPv4 it names 127.0.0.1 as `interface`, for
IPv6 the `loopback_v6_index`.

## Test cases

The tests stand in `tests/external_log_simulator_tests.rs`. They send on the loopback interface only.
`MulticastV4` without an interface has no test case here: its join is reported to the network of the PC.

| Test case | Given | Expected |
|---|---|---|
| `EXTLOG-SIM-01` | `Unicast`; a datagram with a TTL of its own | the address 127.0.0.1; the datagram with its bytes, source, destination, interface and TTL |
| `EXTLOG-SIM-02` | `MulticastV4` on 127.0.0.1; a datagram to the group | the address is the group; the datagram with all of these |
| `EXTLOG-SIM-03` | two simulators at once, a datagram to each | each has a port of its own and records its own datagram alone |
| `EXTLOG-SIM-04` | `MulticastV6` on the loopback interface; a datagram to the group | the address is the group; the datagram with its source, destination, interface and hop limit |
| `EXTLOG-SIM-05` | `MulticastV6` without an index; a datagram to `::1` at its port | the address is the group; the datagram is recorded |
| `EXTLOG-SIM-06` | datagrams of two senders in turn | each once, in the order of arrival, with its own source |
| `EXTLOG-SIM-07` | an empty datagram and the largest one of UDP over IPv4 | both recorded whole |
| `EXTLOG-SIM-08` | `wait_for` a count that has arrived, or arrives while it waits | it returns before `within` has passed, with every datagram recorded |
| `EXTLOG-SIM-09` | `wait_for` more than arrive | it returns what arrived, not before `within` has passed |
| `EXTLOG-SIM-10` | `send_to_last_source` after datagrams of two senders | the last sender alone gets the bytes, from the simulator's port |
| `EXTLOG-SIM-11` | `send_to_last_source` before any datagram | an error of the kind `NotFound` |
| `EXTLOG-SIM-12` | an interface address the PC does not have; a group that is no multicast address, IPv4 and IPv6 | the start returns the PC's error |
| `EXTLOG-SIM-13` | another socket at its port, while it runs and after its drop | refused while it runs, bound after the drop |
| `EXTLOG-SIM-14` | an answer to a sender that is gone, then another datagram | an error of the receiving, and the datagram is recorded |
