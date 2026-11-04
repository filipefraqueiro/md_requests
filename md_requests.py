import json
import requests
import time
import argparse
import os
from dotenv import load_dotenv
from urllib.parse import quote
    
TIMEOUT = 15
VERIFY_SSL = True
#
#
#
def format_data(original, **kargs):
    out = dict()
    for key, value in original.items():
        if isinstance(value, str):
            try:
                out[key] = value.format(**kargs)
            except Exception as ex:
                out[key] = value
                pass
        elif isinstance(value, dict):
            out[key] = format_data(value, **kargs)
        else:        
            out[key] = value

    return out
#
#
#
def escape_endpoint_args(args:dict=None):
    args_out = dict()
    if args:
        for key, value in args.items():
            args_out[key] = quote(value)

    return args_out
#
#
#
def make_request(endpoint_details:dict, print_:bool=False, timeout:int=TIMEOUT, proxies:dict=None, **kargs)->dict:
    """
    Sends an HTTP request to a RESTful API using the provided endpoint details.

    This function builds and executes a request to an API based on a structured dictionary containing:
      - The HTTP method (e.g., GET, POST)
      - The endpoint path (which may include placeholders)
      - Query or body parameters

    Parameters:
        endpoint_details (dict): Dictionary with keys:
            - 'url_base' (str): Base URL for the API (e.g. 'https://gitlab.com/api/v4').
            - 'auth_key' (str): Header key used for authentication (e.g. 'PRIVATE-TOKEN' or 'Authorization').
            - 'auth_value' (str): The token or key value to send with the header.
            - 'auth_position' (str): Type of API key (e.g. 'Header', 'Bearer', 'Token', 'Basic', 'Parameter', 'Body') — used to prefix `auth_value` if applicable.
            - 'headers' (dict, optional): Optional headers.
            - 'endpoint' (str): API path, optionally with placeholders (e.g. '/projects/{id}').
            - 'request_method' (str): HTTP method to use (e.g. 'GET', 'POST').
            - 'params' (dict, optional): Query string request parameters.
            - 'body' (dict, optional): Query request body parameters.
        print_ (bool): If True, prints debug information including URL, parameters, and response.
        **kargs: Additional arguments used to fill placeholders in the endpoint URL (e.g. id=123).

    Returns:
        dict: The JSON-decoded response from the API if successful (status code 200),
              or an error dictionary with status code and message otherwise.
    """
    
    time_i = time.time()

    if not endpoint_details:
        return {"status_code": 400, "data": "Error: No endpoint details provided."}

    url_base = endpoint_details.get("url_base", "").format(**kargs)

    auth_key = endpoint_details.get("auth_key", "Authorization").format(**kargs)

    auth_value = endpoint_details.get("auth_value", "").format(**kargs)

    auth_position = endpoint_details.get("auth_position", "").format(**kargs)

    method = endpoint_details.get("method", "GET")

    endpoint_kargs = escape_endpoint_args(kargs)
    endpoint = endpoint_details.get("endpoint", "").format(**endpoint_kargs)

    url = f"{url_base}{endpoint}"

    params = format_data(endpoint_details.get("params", None), **kargs)

    json_data = format_data(endpoint_details.get("body", None), **kargs)

    files = endpoint_details.get("files", None)

    headers = {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0",
        "Content-Type": "application/json",
    }

    headers.update(endpoint_details.get("headers", dict()))

    if auth_position.lower() == "header":
        headers[auth_key] = auth_value

    elif auth_position.lower() == "bearer":
        headers[auth_key] = f"Bearer {auth_value}"

    elif auth_position.lower() == "basic":
        headers[auth_key] = f"Basic {auth_value}"

    elif auth_position.lower() == "digest":
        headers[auth_key] = f"Digest {auth_value}"

    elif auth_position.lower() == "parameter" or auth_position.lower() == "body":
        params[auth_key] = auth_value

    if print_:
        print("url:", url)
        print("headers:", headers)
        print("params:", params)
        print("json_data:", json_data)
        print("\n")

    try:
        if method in ["POST", "PUT", "PATCH"]:
            req = requests.request(method=method, url=url, params=params, json=json_data, headers=headers, timeout=timeout, verify=VERIFY_SSL, files=files, proxies=proxies)

        else:
            req = requests.request(method=method, url=url, params=params, headers=headers, timeout=timeout, verify=VERIFY_SSL, proxies=proxies)

        if req.status_code == 200:
            error = ""

            try:
                # Attempt to parse JSON
                data = req.json()
            except json.JSONDecodeError as e:
                # Handles invalid JSON format
                error = f"JSON decoding error: {e}"
                data = req.text
            except TypeError as e:
                # Handles non-string inputs
                error = f"Invalid input type: {e}"
                data = req.text

            if print_:
                print(json.dumps(data, indent=4))
                print(f"took: {time.time() - time_i}s")

            return {"status_code": req.status_code, "data": data, "error": error}

        else:
            if print_:
                print({req.text})
                print(f"took: {time.time() - time_i}s")
            return {"status_code": req.status_code, "data": dict(), "error": f"Request Error: {req.text}"}

    except Exception as ex:
        if print_:
            print(f"[Error] {str(ex)}")
            print(f"took: {time.time() - time_i}s")
        return {"status_code": 500, "data": dict(), "error": f"Error: {str(ex)}"}
#
#
#
if __name__ == "__main__":
    parser = argparse.ArgumentParser()

    # file argument
    parser.add_argument(
        "-f",
        "--file",
        type=argparse.FileType("r"),
        required=True,
        help="Input file",
    )

    # string argument
    parser.add_argument(
        "-e",
        "--endpoint",
        type=str,
        required=True,
        help="A string value",
    )
    
    parser.add_argument(
        "-d",
        "--debug",
        action="store_true",
        help="Debug",
    )

    # multiple key=value arguments
    parser.add_argument(
        "pairs",
        nargs="*",
        help="key=value pairs this will overwriet the env vars"
    )

    args = parser.parse_args()
    
    dot_env_file = ".env"

    load_dotenv()
    # load_dotenv(dot_env_file)

    kargs = dict(os.environ)

    for pair in args.pairs:
        key, value = pair.split("=", 1)
        kargs[key] = value
    
    # print(kargs)
    
    endpoints = json.load(args.file)
    
    endpoint_details = endpoints.get(args.endpoint)
    
    out = make_request(endpoint_details, print_=args.debug, **kargs)
    print(json.dumps(out, indent=4))