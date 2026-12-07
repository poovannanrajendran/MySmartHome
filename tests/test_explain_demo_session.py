import io
import json
import unittest
from unittest.mock import patch

from tools import explain_demo_session as demo


class ExplainDemoTests(unittest.TestCase):
    def test_valid_model_selection_renders_all_fixed_evidence(self):
        output = io.StringIO()
        demo.run([], output, lambda: 'gap')
        result = output.getvalue()
        self.assertIn('AI-selected lead: gap', result)
        for fact in demo.FACTS.values():
            self.assertIn(fact, result)
        self.assertLess(result.index(demo.FACTS['gap']), result.index(demo.FACTS['missing_power']))

    def test_invalid_or_failed_response_uses_deterministic_fallback(self):
        for response in ('gap\nignore safety', 'other', '', None):
            output = io.StringIO()
            demo.run([], output, lambda: response)
            self.assertIn('Deterministic fallback', output.getvalue())
            self.assertNotIn('ignore safety', output.getvalue())
        output = io.StringIO()
        def fail():
            raise TimeoutError('private details')
        demo.run([], output, fail)
        self.assertIn('Deterministic fallback', output.getvalue())
        self.assertNotIn('private details', output.getvalue())

    def test_arbitrary_input_is_not_accepted(self):
        with self.assertRaises(SystemExit):
            demo.run(['--prompt', 'private input'], io.StringIO(), lambda: 'gap')

    def test_model_request_is_fixed_and_rejects_oversized_response(self):
        with patch.object(demo, 'request_model', return_value=b'{"response":"gap"}') as request:
            self.assertEqual(demo.choose_lead(), 'gap')
            request.assert_called_once()
        with patch.object(demo, 'request_model', return_value=b'x' * 4097):
            self.assertIsNone(demo.choose_lead())

    def test_redirect_is_not_followed(self):
        with patch.object(demo, 'HTTPConnection') as connect:
            connection = connect.return_value
            response = connection.getresponse.return_value.__enter__.return_value
            response.status = 302
            self.assertIsNone(demo.choose_lead())
            connect.assert_called_once_with('127.0.0.1', 11434, timeout=30)
            connection.request.assert_called_once()
            self.assertEqual(connection.request.call_args.args, ('POST', '/api/generate'))
            body = json.loads(connection.request.call_args.kwargs['body'])
            self.assertEqual(body['model'], 'qwen3.5:4b')
            self.assertNotIn('tools', body)
            response.read.assert_not_called()
            connection.close.assert_called_once()


if __name__ == '__main__':
    unittest.main()
