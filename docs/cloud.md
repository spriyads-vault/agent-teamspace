# Cloud setup

One server, HTTPS, a fixed address and a backup every night. It is the same on AWS, Azure and Google Cloud, so the guides below differ only in how you log in.

This suits a company of up to a few hundred people. [Growing further](#growing-further) says what comes next.

## Before you start

1. Install [Terraform](https://developer.hashicorp.com/terraform/install) 1.6 or newer.
2. Get this folder: `git clone https://github.com/spriyads-vault/agent-teamspace.git && cd agent-teamspace`.
3. Log in to your cloud, as shown here.

| Cloud | Log in | Then |
|---|---|---|
| AWS | `aws configure sso`, or `aws configure` | `cd deploy/terraform/aws` |
| Azure | `az login` | `cd deploy/terraform/azure` and `export TF_VAR_subscription_id=$(az account show --query id --output tsv)` |
| Google | `gcloud auth application-default login` | `cd deploy/terraform/google` and `export TF_VAR_project=<your project id>` |

## Start it

```sh
terraform init
terraform apply
```

Read the list, answer `yes`, and wait about five minutes. Terraform prints two addresses. **Open the longer one first.** It works once, and lets you create your company as its owner. Nobody else can claim your server before you. After that, people join by invite, at the shorter address.

Without a domain, you get a free address such as `https://3-8-120-14.sslip.io`. It has real HTTPS.

## Your own domain

```sh
terraform apply -var domain=team.example.com
```

Then add an **A record** for that name with the `ip` that Terraform prints. If the server exists already, also run `/opt/teamspace/start.sh team.example.com` on it.

## What you can choose

| Setting | Default | What for |
|---|---|---|
| `domain` | empty | Your own address |
| `region` | London | Where your data lives |
| `size` | 2 processors, 4 GB | The server |
| `disk_gb` | 40 | Everything is on this disk |
| `image` | the newest release | A fixed version, such as `ghcr.io/spriyads-vault/agent-teamspace:0.1.0` |

Put them in a file `terraform.tfvars` to keep them.

## Cost

You pay for a small server, a disk, a fixed address and backups. Prices change and differ by region, so check before you start: [AWS](https://calculator.aws), [Azure](https://azure.microsoft.com/pricing/calculator), [Google Cloud](https://cloud.google.com/products/calculator). Models are extra: see [Token cost](token-cost.md).

## Look after it

There is no open SSH port. Open a terminal on the server like this:

| Cloud | Command |
|---|---|
| AWS | `aws ssm start-session --target <instance id>` |
| Azure | Portal, your server, **Run command** |
| Google | `gcloud compute ssh teamspace --tunnel-through-iap` |

| To | Run on the server, in `/opt/teamspace` |
|---|---|
| Update Teamspace | `sudo ./start.sh` |
| See the one-time link again | `sudo grep SETUP_CODE .env`, and put the code after `/#/signup/` |
| See what is wrong | `sudo docker compose logs --tail 50 teamspace` |
| Make a password link | `sudo docker compose exec teamspace /usr/local/bin/teamspace reset-link you@company.com` |
| Send invites by email | Add the `SMTP_` lines from [.env.example](../.env.example) to `.env`, then `sudo ./start.sh` |

**Keep a copy of `.env` in your password manager.** It holds the key that opens your saved API keys. A backup without it cannot open them.

**Backups** are copies of the whole disk, made at 03:00 and kept for 14 days. They hold the database and `.env` together, so give few people access to them. To go back to one, make a new disk from it in your cloud's console and start a server with that disk. Try this once before you need it.

**To end it all,** `terraform destroy` deletes the server and its data. On Google the disk stays, so delete it by hand.

## How safe it is

- Only ports 80 and 443 are open. On Google, its own login service can also reach SSH.
- Passwords and keys are made on the server, so Terraform never sees them. It does know the one-time link for the first sign-up.
- The disk is encrypted. Teamspace runs without root rights and cannot change its own files.
- Ubuntu installs security updates by itself. Teamspace itself updates when you run `start.sh`.
- Keep `terraform.tfstate` private and out of git. `.gitignore` does that here.

## Growing further

One server is one place that can fail. When that matters, move the database to your cloud's managed PostgreSQL, set `DATABASE_URL`, and run two or more copies of the image behind a load balancer. They find each other through the database, so nothing else changes. [Self-hosting](self-hosting.md) lists what they need, and [Speed](performance.md) what one copy can carry.

## What was tested

Each file was checked for correct syntax, and the server files for a correct Docker setup. Nobody has run them on a real cloud account yet, because that needs an account that pays. The checks on GitHub run `terraform validate` for all three. If something fails for you, please [tell us](https://github.com/spriyads-vault/agent-teamspace/issues).
