ci:
    bash ci/check.sh

features:
    bash ci/features.sh

licenses:
    #!/usr/bin/env bash
    set -euo pipefail
    for package in . crates/*; do
        klicense verify-project "$package"
        klicense doctor "$package"
    done

package:
    bash ci/package.sh

gallery:
    bash ci/gallery.sh

compare:
    bash ci/compare.sh

media:
    bash ci/media.sh
