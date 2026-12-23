# The scanners the workflows run, each held to one published image by its digest. Nothing is
# built from this file. It is written as a Dockerfile because Dependabot reads those, so it
# proposes every new version. ci/scanners/run.sh starts them by the name after AS.
#
# They are images and not packages on purpose. Semgrep installed as a package brings about
# seventy others with it, and a list of those here would raise an alert every few days about
# code that never reaches a user. Alerts like that teach people to stop reading them.
FROM semgrep/semgrep:1.189.0@sha256:2408c330d17e5454690bb878ecbe48161ca20dca131c763128f0dc4b01e27d40 AS semgrep
FROM ghcr.io/google/osv-scanner:v2.8.1@sha256:d643fe87a1690564aad3675d994a2b602b03ac8284f54ee832b2222d0c0c2612 AS osv-scanner
FROM rhysd/actionlint:1.7.12@sha256:b1934ee5f1c509618f2508e6eb47ee0d3520686341fec936f3b79331f9315667 AS actionlint
