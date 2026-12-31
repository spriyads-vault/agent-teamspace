# Builds one small image with the server and the web app.

# The web app
FROM node:26-bookworm-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

# The server
FROM rust:1-bookworm AS server
WORKDIR /src
COPY . .
RUN cargo build --release --locked --package teamspace-server

# Holds only the program and the files it needs: no shell, no package manager,
# and it does not run as root.
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=server /src/target/release/teamspace /usr/local/bin/teamspace
COPY --from=web /web/dist /srv/web
ENV TEAMSPACE_WEB_DIR=/srv/web PORT=8080
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/teamspace"]
