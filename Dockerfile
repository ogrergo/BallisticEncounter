# Serveur du duel en ligne. L'hébergeur fournit le port dans $PORT.
FROM rust:1-slim-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p ballistic-server

FROM debian:bookworm-slim
COPY --from=build /src/target/release/ballistic-server /usr/local/bin/ballistic-server
ENV PORT=9000
EXPOSE 9000
CMD ["ballistic-server"]
