FROM rust:1.79-bookworm

RUN apt-get update
RUN apt-get -y install --no-install-recommends nodejs npm \
    libwebkit2gtk-4.0-dev \
    build-essential \
    curl \
    wget \
    libssl-dev \
    libgtk-3-dev \
    libayatana-appindicator3-dev \
    librsvg2-dev \
    && apt-get clean -y && rm -rf /var/lib/apt/lists/* 

RUN cargo install tauri-cli && npm install -g yarn

WORKDIR /work/desktop-app

CMD /bin/bash