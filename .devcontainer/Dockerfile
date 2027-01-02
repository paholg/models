FROM mcr.microsoft.com/devcontainers/base:ubuntu-24.04

# Volumes are mounted at these, and take their owner from here.
RUN install -d -o vscode -g vscode /nix /cache /target

USER vscode
ENV USER=vscode \
    PATH="/home/vscode/.nix-profile/bin:${PATH}"

# Docker copies the image's /nix to the nix volume when that volume is empty.
# The profile is kept in /nix too, so that a later image, with another nix in
# it, still uses the nix that the volume has.
RUN mkdir -p /nix/var/nix-user-state ~/.local/state ~/.config/nix \
    && ln -s /nix/var/nix-user-state ~/.local/state/nix \
    && echo 'experimental-features = nix-command flakes' > ~/.config/nix/nix.conf \
    && curl --proto '=https' --tlsv1.2 -sSfL https://nixos.org/nix/install \
        | sh -s -- --no-daemon --no-modify-profile \
    && ln -sfn ~/.local/state/nix/profiles/profile ~/.nix-profile

WORKDIR /workspace
