# Example pipeline
fetch
lint: fetch
build: fetch
test: build ; retries=2 ; fail=1
package: test, lint
deploy: package
