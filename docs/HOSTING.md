# Hosting the web service

[Español](es/ALOJAR.md)

To use the app from any phone, on your own domain. It uses less than 10 MB of RAM, plus 100 to 190 while it reads with a
natural voice: the cheapest server will do. Do a test live first: how TikTok answers each provider has not been checked.

**For your own lives, home is better.** The computer you stream from is on anyway, costs nothing more and has a screen, so
you can answer TikTok when it wants to check that a person is there.

## At home, and reached from anywhere

The app runs on your computer with a password, and a free tunnel gives it an address with HTTPS. No ports are opened on the
router:

```
cenzontle-live --password "a long password"
```

If other people have an account on that computer, use the `TTS_PASSWORD` variable instead: they can't see it there.

- **Only for you:** [Tailscale](https://tailscale.com/docs/features/tailscale-serve) on the computer and the phone, and
  then `tailscale serve 8765`. Nobody else can reach the address.
- **With your own domain:** a [Cloudflare tunnel](https://developers.cloudflare.com/tunnel/) to `http://localhost:8765`. Not
  its “quick tunnels”: they are only for testing and cut the live events.

## On a server with your domain

You need a Linux server with [Docker](https://docs.docker.com/engine/install/), ports 80 and 443 open and a domain (A
record) pointing to it:

```bash
mkdir tts && cd tts
curl -O https://raw.githubusercontent.com/AdairRempty/cenzontle-live/main/compose.yml
curl -o .env https://raw.githubusercontent.com/AdairRempty/cenzontle-live/main/.env.example
nano .env                # your domain and your password
docker compose up -d     # the HTTPS certificate is requested by itself
```

To update: `docker compose pull && docker compose up -d`.

## If it does not connect to TikTok

Sometimes TikTok wants to check that a person is there before letting a visitor in. On your computer or phone the app can
show its page, but a server has no screen: it only keeps trying by itself, at most a minute apart, and remembers the
permission once it has it. If it does not get through, TikTok may not trust that provider's network. The way out is to run
the app [at home](#at-home-and-reached-from-anywhere).

## Without Docker

Behind any proxy with HTTPS on the same machine, such as Caddy. If the proxy is on another one, set `TTS_BEHIND_PROXY=1` and
let nobody else reach the app. Without a proxy, the password travels in plain sight:

```
TTS_PASSWORD='a long password' ./cenzontle-live --server --bind 127.0.0.1
```

On a server the app does not control programs of the computer: no OBS, VTube Studio, Minecraft, Streamer.bot or keys. Webhooks
have to start with `https://`.

## Without a server of your own

Services that run container images also work, with `ghcr.io/adairrempty/cenzontle-live`. They need the
variables `TTS_PASSWORD` and `TTS_BEHIND_PROXY=1` and, to keep settings and voices, a volume in `/data`.

| | [Render](https://render.com/docs/free), free plan | [Railway](https://docs.railway.com/reference/pricing/plans), 5 USD a month |
|---|---|---|
| Turns off | After 15 minutes without visits. With the phone or an overlay open, no | No |
| Keeps settings and voices | No: they are lost when it turns off | Yes, with a volume in `/data` and the variable `RAILWAY_RUN_UID=0` |
