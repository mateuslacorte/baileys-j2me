packer {
  required_plugins {
    digitalocean = {
      version = ">= 1.4.0, < 2.0.0"
      source  = "github.com/digitalocean/digitalocean"
    }
  }
}
variable "api_token" {
  type      = string
  sensitive = true
  default   = env("DIGITALOCEAN_TOKEN")
}
variable "source_ref" {
  type = string
  validation {
    condition     = can(regex("^[0-9a-f]{40}$", var.source_ref))
    error_message = "source_ref must be a published full Git commit SHA."
  }
}
source "digitalocean" "baileys" {
  api_token     = var.api_token
  image         = "ubuntu-24-04-x64"
  region        = "nyc3"
  size          = "s-2vcpu-4gb"
  ssh_username  = "root"
  snapshot_name = "baileys-j2me-{{timestamp}}"
}
build {
  sources = ["source.digitalocean.baileys"]
  provisioner "shell" {
    environment_vars = ["SOURCE_REF=${var.source_ref}"]
    script = "deploy/digitalocean/install.sh"
  }
  # Run the official Marketplace cleanup and image checker before submission.
  # See README.md: this template builds a candidate, not an approved listing.
  post-processor "manifest" {
    output = "deploy/digitalocean/manifest.json"
  }
}
