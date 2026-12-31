# Teamspace on Google Cloud: one server, a fixed address and a backup every night.
terraform {
  required_version = ">= 1.6"
  required_providers {
    random = { source = "hashicorp/random", version = "~> 3.6" }
    google = { source = "hashicorp/google", version = "~> 7.0" }
  }
}

provider "google" {
  project = var.project
  region  = var.region
}

resource "google_project_service" "compute" {
  service            = "compute.googleapis.com"
  disable_on_destroy = false
}

resource "google_compute_network" "teamspace" {
  name                    = "teamspace"
  auto_create_subnetworks = false
  depends_on              = [google_project_service.compute]
}

resource "google_compute_subnetwork" "teamspace" {
  name          = "teamspace"
  network       = google_compute_network.teamspace.id
  ip_cidr_range = "10.20.0.0/26"
}

resource "google_compute_address" "teamspace" {
  name       = "teamspace"
  depends_on = [google_project_service.compute]
}

# Only web traffic comes in from everywhere.
resource "google_compute_firewall" "web" {
  name          = "teamspace-web"
  network       = google_compute_network.teamspace.id
  source_ranges = ["0.0.0.0/0"]
  target_tags   = ["teamspace"]
  allow {
    protocol = "tcp"
    ports    = ["80", "443"]
  }
  allow {
    protocol = "udp"
    ports    = ["443"]
  }
}

# SSH works only through Google's own login, from this address range.
resource "google_compute_firewall" "login" {
  name          = "teamspace-login"
  network       = google_compute_network.teamspace.id
  source_ranges = ["35.235.240.0/20"]
  target_tags   = ["teamspace"]
  allow {
    protocol = "tcp"
    ports    = ["22"]
  }
}

resource "google_compute_instance" "teamspace" {
  name         = "teamspace"
  zone         = "${var.region}-b"
  machine_type = var.size
  tags         = ["teamspace"]

  boot_disk {
    auto_delete = false
    initialize_params {
      image = "ubuntu-os-cloud/ubuntu-2404-lts-amd64"
      size  = var.disk_gb
      type  = "pd-balanced"
    }
  }
  network_interface {
    subnetwork = google_compute_subnetwork.teamspace.id
    access_config { nat_ip = google_compute_address.teamspace.address }
  }
  metadata = {
    user-data      = local.server
    enable-oslogin = "TRUE"
  }
  shielded_instance_config {
    enable_secure_boot = true
    enable_vtpm        = true
  }
  # A newer start file or image must not replace the server that holds your data.
  lifecycle { ignore_changes = [metadata["user-data"], boot_disk[0].initialize_params[0].image] }
}

resource "google_compute_resource_policy" "nightly" {
  name       = "teamspace-nightly"
  region     = var.region
  depends_on = [google_project_service.compute]
  snapshot_schedule_policy {
    schedule {
      daily_schedule {
        days_in_cycle = 1
        start_time    = "03:00"
      }
    }
    retention_policy { max_retention_days = 14 }
  }
}

resource "google_compute_disk_resource_policy_attachment" "nightly" {
  name = google_compute_resource_policy.nightly.name
  disk = google_compute_instance.teamspace.name
  zone = google_compute_instance.teamspace.zone
}

# Whoever opens the printed link first becomes the owner. It works once.
resource "random_password" "setup" {
  length  = 24
  special = false
}

locals {
  domain = var.domain != "" ? var.domain : "${replace(google_compute_address.teamspace.address, ".", "-")}.sslip.io"
  server = templatefile("${path.module}/../server.yaml.tftpl", {
    compose   = filebase64("${path.module}/../../cloud/compose.yaml")
    caddyfile = filebase64("${path.module}/../../cloud/Caddyfile")
    start     = filebase64("${path.module}/../../cloud/start.sh")
    database  = filebase64("${path.module}/../../database.sh")
    image     = var.image
    domain    = local.domain
    setup     = random_password.setup.result
  })
}
