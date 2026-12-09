"""Send a product-only bug summary from a Voyage to the receiving Armada project."""
import argparse
import json
from pathlib import Path
import subprocess
import sys


def call(directory, op, **fields):
    cli = Path(__file__).with_name("fleet.py")
    result = subprocess.run([sys.executable, cli, directory, op], input=json.dumps(fields),
                            text=True, capture_output=True, check=True)
    return json.loads(result.stdout)["ok"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("store", "voyage", "report_id", "product_summary"):
        parser.add_argument(field)
    args = parser.parse_args()
    receipt = call(args.store, "report_armada_issue", voyage=args.voyage, request=args.report_id,
                   summary=args.product_summary)
    print(json.dumps(receipt))
