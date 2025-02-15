FROM rust:1.84

RUN apt-get update
RUN apt-get -y install --no-install-recommends nodejs npm \
    libwebkit2gtk-4.0-dev \
    libwebkit2gtk-4.1-dev \
    libappindicator3-dev \
    librsvg2-dev \
    patchelf \
    build-essential \
    curl \
    wget \
    libssl-dev \
    libgtk-3-dev \
    libayatana-appindicator3-dev \
    librsvg2-dev \
    libjavascriptcoregtk-4.1-dev \
    libsoup-3.0-dev \
    pkg-config \
    clang \
    libobjc2 \
    && apt-get clean -y && rm -rf /var/lib/apt/lists/* 

RUN cargo install tauri-cli
RUN npm install -g yarn

WORKDIR /work/lol-tourney-ui-desktop

CMD /bin/bash