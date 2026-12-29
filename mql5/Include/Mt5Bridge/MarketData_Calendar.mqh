//+------------------------------------------------------------------+
//| MarketData_Calendar.mqh                                          |
//| MT5 Bridge — economic calendar handlers.                         |
//+------------------------------------------------------------------+

void HandleCalendarEvents(long h, const uchar &payload[], uint len) {
    int off = 0;
    ulong from = 0, to = 0;
    if (!SafeUnpackU64(payload, off, len, from) ||
        !SafeUnpackU64(payload, off, len, to)) {
        SendError(h);
        return;
    }

    // Event values in the requested time window: id, time, actual_value,
    // forecast_value, prev_value (MqlCalendarValue exposes these on build 6283).
    MqlCalendarValue values[];
    int total = CalendarValueHistory(values, (datetime)from, (datetime)to, "", "");
    if (total < 0) {
        SendError(h);
        return;
    }

    // Country lookup table: country_id -> {name, code, currency}.
    MqlCalendarCountry countries[];
    int ctotal = CalendarCountries(countries);

    uchar data[];
    for (int i = 0; i < total; i++) {
        // Enrich each event value with metadata: name (title), importance,
        // country_id (MqlCalendarEvent exposes these on build 6283).
        MqlCalendarEvent event;
        bool have_event = CalendarEventById(values[i].event_id, event);

        // Resolve country name and currency from the country lookup table.
        string country = "";
        string currency = "";
        for (int k = 0; k < ctotal; k++) {
            if (countries[k].id == event.country_id) {
                country = countries[k].name;
                currency = countries[k].currency;
                break;
            }
        }

        PackU64(data, (ulong)values[i].id);
        // Calendar event times are broker server time; normalize only when UTC conversion is enabled.
        PackI64(data, (long)ConvertServerTimeToUTC(values[i].time));
        PackStr(data, country);
        PackStr(data, currency);
        PackU8(data, (uchar)(have_event ? event.importance : 0));
        PackStr(data, have_event ? event.name : "");
        PackF64(data, values[i].HasActualValue() ? values[i].GetActualValue() : 0.0);
        PackU8(data, (uchar)(values[i].HasActualValue() ? 1 : 0));
        PackF64(data, values[i].HasForecastValue() ? values[i].GetForecastValue() : 0.0);
        PackU8(data, (uchar)(values[i].HasForecastValue() ? 1 : 0));
        PackF64(data, values[i].HasPreviousValue() ? values[i].GetPreviousValue() : 0.0);
        PackU8(data, (uchar)(values[i].HasPreviousValue() ? 1 : 0));
    }
    // End-of-stream terminator: id == 0.
    PackU64(data, 0);
    SendResponse(h, total, data, (uint)ArraySize(data));
}
void HandleCalendarCountries(long h) {
    MqlCalendarCountry countries[];
    int total = CalendarCountries(countries);
    if (total < 0) {
        SendError(h);
        return;
    }

    uchar data[];
    for (int i = 0; i < total; i++) {
        PackStr(data, countries[i].name);
        PackStr(data, countries[i].code);
        PackStr(data, countries[i].currency);
        PackStr(data, countries[i].currency_symbol);
        PackStr(data, countries[i].url_name);
    }
    PackU32(data, 0); // end-of-stream terminator (empty name)
    SendResponse(h, total, data, (uint)ArraySize(data));
}
