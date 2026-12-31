# What you can choose. Only the ones without a default must be set.
variable "region" {
  description = "Where the server runs."
  type        = string
  default     = "eu-west-2"
}

variable "size" {
  description = "The kind of server. This one has 2 processors and 4 GB of memory."
  type        = string
  default     = "t3.medium"
}

variable "domain" {
  description = "Your own domain, such as team.example.com. Leave it empty to use a free address made from the server's IP."
  type        = string
  default     = ""
  validation {
    condition     = can(regex("^[a-z0-9.-]*$", var.domain))
    error_message = "Write only the name, such as team.example.com."
  }
}

variable "image" {
  description = "The Teamspace image to run."
  type        = string
  default     = "ghcr.io/spriyads-vault/agent-teamspace:latest"
  validation {
    condition     = can(regex("^[a-zA-Z0-9./:@_-]+$", var.image))
    error_message = "This is not an image name."
  }
}

variable "disk_gb" {
  description = "Size of the disk that holds everything."
  type        = number
  default     = 40
}
