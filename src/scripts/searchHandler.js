import { bangs } from "../data/bangs.js";

// Handle client-side redirects for search queries
const urlParams = new URLSearchParams(window.location.search);
const query = urlParams.get('q');

if (query && query.trim() !== "") {
    const redirectUrl = getBangRedirectUrl(query);
    if (redirectUrl) {
        window.location.replace(redirectUrl);
    }
}

function getBangRedirectUrl(query) {
    if (!query || query.trim() === "") {
        return null;
    }
    window.stop();

    const match = query.match(/!(\S+)/i);
    const bangCandidate = match ? match[1].toLowerCase() : "g";
    const selectedBang = bangs.find(b => b.t === bangCandidate);

    if (!selectedBang) {
        return null;
    }

    // Remove the first bang from the query
    const cleanQuery = query.replace(/!\S+\s*/i, "").trim();

    // Format of the url is:
    // https://www.google.com/search?q={{{s}}}
    const searchUrl = selectedBang.u.replace(
        "{{{s}}}",
        // Replace %2F with / to fix formats like "!ghr+t3dotgg/unduck"
        encodeURIComponent(cleanQuery).replace(/%2F/g, "/")
    );
    
    return searchUrl;
} 