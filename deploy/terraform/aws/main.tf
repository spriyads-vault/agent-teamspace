# Teamspace on AWS: one server, a fixed address and a backup every night.
terraform {
  required_version = ">= 1.6"
  required_providers {
    random = { source = "hashicorp/random", version = "~> 3.6" }
    aws    = { source = "hashicorp/aws", version = "~> 6.0" }
  }
}

provider "aws" {
  region = var.region
  default_tags { tags = { app = "teamspace" } }
}

data "aws_ssm_parameter" "ubuntu" {
  name = "/aws/service/canonical/ubuntu/server/24.04/stable/current/amd64/hvm/ebs-gp3/ami-id"
}

data "aws_vpc" "default" { default = true }

data "aws_subnets" "default" {
  filter {
    name   = "vpc-id"
    values = [data.aws_vpc.default.id]
  }
  filter {
    name   = "default-for-az"
    values = ["true"]
  }
}

resource "aws_eip" "teamspace" { domain = "vpc" }

resource "aws_eip_association" "teamspace" {
  instance_id   = aws_instance.teamspace.id
  allocation_id = aws_eip.teamspace.id
}

# Only web traffic comes in. There is no SSH: use Session Manager instead.
resource "aws_security_group" "teamspace" {
  name        = "teamspace"
  description = "Web traffic to Teamspace"
  vpc_id      = data.aws_vpc.default.id
  dynamic "ingress" {
    for_each = { http = [80, "tcp"], https = [443, "tcp"], http3 = [443, "udp"] }
    content {
      description = ingress.key
      from_port   = ingress.value[0]
      to_port     = ingress.value[0]
      protocol    = ingress.value[1]
      cidr_blocks = ["0.0.0.0/0"]
    }
  }
  egress {
    description = "Models, GitHub, mail and updates"
    from_port   = 0
    to_port     = 0
    protocol    = "-1"
    cidr_blocks = ["0.0.0.0/0"]
  }
}

resource "aws_iam_role" "teamspace" {
  name_prefix = "teamspace-"
  assume_role_policy = jsonencode({
    Version   = "2012-10-17"
    Statement = [{ Effect = "Allow", Action = "sts:AssumeRole", Principal = { Service = "ec2.amazonaws.com" } }]
  })
}

resource "aws_iam_role_policy_attachment" "session_manager" {
  role       = aws_iam_role.teamspace.name
  policy_arn = "arn:aws:iam::aws:policy/AmazonSSMManagedInstanceCore"
}

resource "aws_iam_instance_profile" "teamspace" {
  name_prefix = "teamspace-"
  role        = aws_iam_role.teamspace.name
}

resource "aws_instance" "teamspace" {
  ami                    = data.aws_ssm_parameter.ubuntu.value
  instance_type          = var.size
  subnet_id              = data.aws_subnets.default.ids[0]
  vpc_security_group_ids = [aws_security_group.teamspace.id]
  iam_instance_profile   = aws_iam_instance_profile.teamspace.name
  user_data_base64       = base64gzip(local.server)
  tags                   = { Name = "teamspace", backup = "teamspace" }

  metadata_options {
    http_tokens                 = "required"
    http_put_response_hop_limit = 1
  }
  root_block_device {
    volume_type = "gp3"
    volume_size = var.disk_gb
    encrypted   = true
    tags        = { backup = "teamspace" }
  }
  # A newer Ubuntu image must not replace the server that holds your data.
  lifecycle { ignore_changes = [ami, user_data_base64] }
}

resource "aws_iam_role" "backup" {
  name_prefix = "teamspace-backup-"
  assume_role_policy = jsonencode({
    Version   = "2012-10-17"
    Statement = [{ Effect = "Allow", Action = "sts:AssumeRole", Principal = { Service = "dlm.amazonaws.com" } }]
  })
}

resource "aws_iam_role_policy_attachment" "backup" {
  role       = aws_iam_role.backup.name
  policy_arn = "arn:aws:iam::aws:policy/service-role/AWSDataLifecycleManagerServiceRole"
}

resource "aws_dlm_lifecycle_policy" "nightly" {
  description        = "Teamspace, every night, kept for 14 days"
  execution_role_arn = aws_iam_role.backup.arn
  policy_details {
    resource_types = ["VOLUME"]
    target_tags    = { backup = "teamspace" }
    schedule {
      name = "nightly"
      create_rule {
        interval      = 24
        interval_unit = "HOURS"
        times         = ["03:00"]
      }
      retain_rule { count = 14 }
      copy_tags = true
    }
  }
}

# Whoever opens the printed link first becomes the owner. It works once.
resource "random_password" "setup" {
  length  = 24
  special = false
}

locals {
  domain = var.domain != "" ? var.domain : "${replace(aws_eip.teamspace.public_ip, ".", "-")}.sslip.io"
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
