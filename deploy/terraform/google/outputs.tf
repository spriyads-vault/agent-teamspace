# What Terraform tells you at the end.
output "create_your_company" {
  description = "Open this about three minutes after Terraform ends. It works once."
  value       = nonsensitive("https://${local.domain}/#/signup/${random_password.setup.result}")
}

output "address" {
  description = "The address for your team, once your company exists."
  value       = "https://${local.domain}"
}

output "ip" {
  description = "For your own domain, add an A record that points here."
  value       = google_compute_address.teamspace.address
}
