# Teamspace on Azure: one server, a fixed address and a backup every night.
terraform {
  required_version = ">= 1.6"
  required_providers {
    random  = { source = "hashicorp/random", version = "~> 3.6" }
    azurerm = { source = "hashicorp/azurerm", version = "~> 4.0" }
    tls     = { source = "hashicorp/tls", version = "~> 4.0" }
  }
}

provider "azurerm" {
  subscription_id = var.subscription_id
  features {}
}

resource "azurerm_resource_group" "teamspace" {
  name     = "teamspace"
  location = var.region
}

resource "azurerm_virtual_network" "teamspace" {
  name                = "teamspace"
  location            = azurerm_resource_group.teamspace.location
  resource_group_name = azurerm_resource_group.teamspace.name
  address_space       = ["10.20.0.0/24"]
}

resource "azurerm_subnet" "teamspace" {
  name                 = "teamspace"
  resource_group_name  = azurerm_resource_group.teamspace.name
  virtual_network_name = azurerm_virtual_network.teamspace.name
  address_prefixes     = ["10.20.0.0/26"]
}

resource "azurerm_public_ip" "teamspace" {
  name                = "teamspace"
  location            = azurerm_resource_group.teamspace.location
  resource_group_name = azurerm_resource_group.teamspace.name
  allocation_method   = "Static"
  sku                 = "Standard"
}

# Only web traffic comes in. There is no SSH: use "Run command" instead.
resource "azurerm_network_security_group" "teamspace" {
  name                = "teamspace"
  location            = azurerm_resource_group.teamspace.location
  resource_group_name = azurerm_resource_group.teamspace.name
  security_rule {
    name                       = "web"
    priority                   = 100
    direction                  = "Inbound"
    access                     = "Allow"
    protocol                   = "*"
    source_port_range          = "*"
    destination_port_ranges    = ["80", "443"]
    source_address_prefix      = "Internet"
    destination_address_prefix = "*"
  }
}

resource "azurerm_network_interface" "teamspace" {
  name                = "teamspace"
  location            = azurerm_resource_group.teamspace.location
  resource_group_name = azurerm_resource_group.teamspace.name
  ip_configuration {
    name                          = "main"
    subnet_id                     = azurerm_subnet.teamspace.id
    private_ip_address_allocation = "Dynamic"
    public_ip_address_id          = azurerm_public_ip.teamspace.id
  }
}

resource "azurerm_network_interface_security_group_association" "teamspace" {
  network_interface_id      = azurerm_network_interface.teamspace.id
  network_security_group_id = azurerm_network_security_group.teamspace.id
}

# Azure insists on a key. Nobody uses it, because SSH is closed.
resource "tls_private_key" "unused" { algorithm = "RSA" }

resource "azurerm_linux_virtual_machine" "teamspace" {
  name                  = "teamspace"
  location              = azurerm_resource_group.teamspace.location
  resource_group_name   = azurerm_resource_group.teamspace.name
  size                  = var.size
  admin_username        = "teamspace"
  network_interface_ids = [azurerm_network_interface.teamspace.id]
  custom_data           = base64gzip(local.server)
  secure_boot_enabled   = true
  vtpm_enabled          = true

  admin_ssh_key {
    username   = "teamspace"
    public_key = tls_private_key.unused.public_key_openssh
  }
  os_disk {
    caching              = "ReadWrite"
    storage_account_type = "Premium_LRS"
    disk_size_gb         = var.disk_gb
  }
  source_image_reference {
    publisher = "Canonical"
    offer     = "ubuntu-24_04-lts"
    sku       = "server"
    version   = "latest"
  }
  # A newer start file must not replace the server that holds your data.
  lifecycle { ignore_changes = [custom_data] }
}

resource "azurerm_recovery_services_vault" "teamspace" {
  name                = "teamspace"
  location            = azurerm_resource_group.teamspace.location
  resource_group_name = azurerm_resource_group.teamspace.name
  sku                 = "Standard"
}

resource "azurerm_backup_policy_vm" "nightly" {
  name                = "nightly"
  resource_group_name = azurerm_resource_group.teamspace.name
  recovery_vault_name = azurerm_recovery_services_vault.teamspace.name
  policy_type         = "V2"
  backup {
    frequency = "Daily"
    time      = "03:00"
  }
  retention_daily { count = 14 }
}

resource "azurerm_backup_protected_vm" "teamspace" {
  resource_group_name = azurerm_resource_group.teamspace.name
  recovery_vault_name = azurerm_recovery_services_vault.teamspace.name
  source_vm_id        = azurerm_linux_virtual_machine.teamspace.id
  backup_policy_id    = azurerm_backup_policy_vm.nightly.id
}

# Whoever opens the printed link first becomes the owner. It works once.
resource "random_password" "setup" {
  length  = 24
  special = false
}

locals {
  domain = var.domain != "" ? var.domain : "${replace(azurerm_public_ip.teamspace.ip_address, ".", "-")}.sslip.io"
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
