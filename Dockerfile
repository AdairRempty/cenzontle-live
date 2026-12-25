# Built on Ubuntu 22.04 so that the same program also works on its own, on almost any Linux since 2022.
# To take it out: docker build --target program --output . .
FROM ubuntu:22.04 AS build
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates gcc libc6-dev libssl-dev pkg-config
COPY --from=rust:1-slim /usr/local/rustup /usr/local/rustup
COPY --from=rust:1-slim /usr/local/cargo /usr/local/cargo
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
WORKDIR /app
COPY . .
RUN cargo build --release --locked

FROM scratch AS program
COPY --from=build /app/target/release/cenzontle-live /

# Alpine won't do: the engine of the natural voices needs glibc.
FROM ubuntu:24.04
# espeak-ng (GPL-3.0) is Ubuntu's package as it comes, and the app runs it as a separate program.
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates espeak-ng libssl3t64 \
 && rm -rf /var/lib/apt/lists/* \
 && install -d -o 1000 -g 1000 /data
COPY --from=program /cenzontle-live /usr/local/bin/
COPY LICENSE TERMS.md THIRD-PARTY-LICENSES.txt /usr/share/doc/cenzontle-live/
LABEL org.opencontainers.image.title="cenzontle-live" \
      org.opencontainers.image.description="Voice, alerts and overlays for TikTok lives. Free and with its code in the open." \
      org.opencontainers.image.source="https://github.com/AdairRempty/cenzontle-live" \
      org.opencontainers.image.licenses="LicenseRef-Apache-2.0-WITH-Commons-Clause"
# Settings, history and voices. A volume has to be mounted here so they are not lost. It is not declared
# with VOLUME because some hosting services reject the image.
ENV XDG_CONFIG_HOME=/data XDG_DATA_HOME=/data
USER 1000:1000
EXPOSE 8765
# As the first process of the container, the app would ignore the usual signal.
STOPSIGNAL SIGKILL
# bash is enough: no need to install curl.
HEALTHCHECK --timeout=5s CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/${PORT:-8765} && printf 'GET /icon.svg HTTP/1.1\\r\\n\\r\\n' >&3 && read -r r <&3 && [[ $r == *' 200 '* ]]"]
ENTRYPOINT ["cenzontle-live", "--server"]
