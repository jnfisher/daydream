# Daydream on your own tailnet

An optional helper for [Tailscale](https://tailscale.com) users: run Daydream on one machine
(a Linux box, a Raspberry Pi, a Mac) and open it from your other devices on the same tailnet.
Nothing goes on the internet. If you don't use Tailscale, run `daydream serve` yourself; and to
put Daydream on the internet for hosted agents, see [deploy-funnel.md](deploy-funnel.md).

[`tools/deploy/tailnet.sh`](../tools/deploy/tailnet.sh) is [`funnel.sh`](../tools/deploy/funnel.sh)
with `DAYDREAM_TAILNET_ONLY=1`, so it sets up the same things, as your own user: the daydream
binary from the latest [GitHub release](https://github.com/jnfisher/daydream/releases) (checked
against its `SHA256SUMS`), the stock 1.11p world as a realm, an access token in `~/.config/daydream/env`,
and `daydream serve` as a user service that keeps running after you log out and after a
reboot. What it does differently:

- no Funnel and no `tailscale serve`, so anything else the machine already serves (on 443 or
  elsewhere) is left alone;
- Daydream listens on the machine's tailnet address (`tailscale ip -4`) at port 7340
  (`DAYDREAM_PORT` to change it), not on the home network;
- it installs a release rather than building from source, so it takes a minute, needs no
  compiler, and updates when a new release is published (not on every commit to main).
  `DAYDREAM_INSTALL=source` builds from source instead (`DAYDREAM_REF` picks the branch);
  `DAYDREAM_RELEASE=v0.2.0` holds it at one release. Both are remembered.

Releases are built for Linux on x86_64 and arm64 (static, so any distribution) and for macOS.

## What you need

- Linux with systemd and `curl`, or macOS.
- Tailscale installed and logged in, with MagicDNS on.
- On a Raspberry Pi: the 64-bit Raspberry Pi OS (`uname -m` says `aarch64`); there is no
  32-bit release.
- Only with `DAYDREAM_INSTALL=source`: `git` and a C compiler
  (`sudo apt install git build-essential`, or `xcode-select --install`). A source build on a
  Pi 4 takes the better part of an hour.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/jnfisher/daydream/main/tools/deploy/tailnet.sh -o tailnet.sh
bash tailnet.sh
```

It asks for `sudo` once, for `loginctl enable-linger`, and ends with the address.

## Open it

From any device on the tailnet: `http://<machine>:7340/` (or
`http://<machine>.<tailnet>.ts.net:7340/`). Sign in once with the token, which is on the
machine:

```sh
grep DAYDREAM_TOKEN ~/.config/daydream/env
```

It is plain http. Tailscale encrypts the traffic between your devices, but the browser still
says "not secure". Claude Code on a tailnet machine reaches the MCP server at
`http://<machine>:7340/mcp` with `Authorization: Bearer <token>`.

## Update, stop

```sh
daydream-tailnet update            # install and restart when there is a newer release
daydream-tailnet auto-update on    # check every 15 minutes (off to stop)
daydream-tailnet off               # stop the service; the realm and the token stay
journalctl --user -u daydream      # logs (macOS: ~/Library/Logs/daydream/serve.log)
```

The other settings work as in [deploy-funnel.md](deploy-funnel.md) (`DAYDREAM_REF`,
`DAYDREAM_RESET_REALM`, `DAYDREAM_NEW_TOKEN`). After a reboot, if Daydream starts before
Tailscale has its address, the service retries every 5 seconds until it can listen.
