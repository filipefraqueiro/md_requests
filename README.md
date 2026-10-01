# How To

Create a json file with the endpoints and required information, like api_details.json:

```json
{
    "endpoint1": {
        "description": "",
        "url_base": "https://www.example.com",
        "auth_key": "",
        "auth_value": "{TEST_API_KEY}",
        "auth_position": "",
        "endpoint": "/route1",
        "method": "GET",
        "headers": {},
        "params": {
            "param1": "test",
            "param2": "{ARG1_VALUE}"
        },
        "body": {}
    },
    "endpoint2": {
        "description": "",
        "url_base": "https://www.example.com",
        "auth_key": "",
        "auth_value": "",
        "auth_position": "",
        "endpoint": "/route2",
        "method": "POST",
        "headers": {},
        "params": {},
        "body": {
            "body1": "{ARG2_VALUE}"
        }
    }
}
```

By default if search for key:value pairs in the .env file located next to the executable.
You can specify a .env file with --env-filename flag

Run:

```bash
md_requests --filename api_details.json --endpoint endpoint1 ARG1_VALUE=ARG1_VALUE ARG2_VALUE=ARG2_VALUE
```