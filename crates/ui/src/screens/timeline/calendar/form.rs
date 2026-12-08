//! The calendar form as typed, and the calendar it makes. Unknown keys of the stored
//! calendar and of each month are kept.

use wa_domain::{Extra, Month, StoryCalendar};

/// One month row as typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonthRow {
    /// Its name.
    pub name: String,
    /// Its day count, as typed.
    pub days: String,
    /// Keys of the stored month this version does not know.
    pub extra: Extra,
}

/// The whole form as typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    /// How years read, `#` for the number.
    pub year_format: String,
    /// The first year, as typed.
    pub first_year: String,
    /// Weekday names, separated by commas.
    pub weekdays: String,
    /// The months, in order.
    pub months: Vec<MonthRow>,
}

impl Form {
    /// The form showing `calendar`.
    pub fn of(calendar: &StoryCalendar) -> Self {
        let months = calendar.months.iter().map(|month| MonthRow {
            name: month.name.clone(),
            days: month.days.to_string(),
            extra: month.extra.clone(),
        });
        Self {
            year_format: calendar.year_format.clone(),
            first_year: calendar.first_year.to_string(),
            weekdays: calendar.weekdays.join(", "),
            months: months.collect(),
        }
    }

    /// The calendar the form describes, built on `base`.
    ///
    /// # Errors
    ///
    /// What is wrong with the form, in plain words.
    pub fn calendar(&self, base: &StoryCalendar) -> Result<StoryCalendar, &'static str> {
        let first_year = match self.first_year.trim() {
            "" => 1,
            typed => typed
                .parse()
                .map_err(|_err| "The first year is a whole number.")?,
        };
        let mut months = Vec::new();
        for row in &self.months {
            let days = row
                .days
                .trim()
                .parse()
                .map_err(|_err| "Each month needs a number of days.")?;
            months.push(Month {
                name: row.name.trim().to_owned(),
                days,
                extra: row.extra.clone(),
            });
        }
        let weekdays = self
            .weekdays
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        let calendar = StoryCalendar {
            months,
            weekdays,
            first_year,
            year_format: self.year_format.trim().to_owned(),
            ..base.clone()
        };
        match calendar.problem() {
            Some(problem) => Err(problem),
            None => Ok(calendar),
        }
    }
}

/// Twelve months of 30 days, to rename: a start for a new calendar.
pub fn twelve() -> Vec<MonthRow> {
    (1..=12)
        .map(|number| MonthRow {
            name: format!("Month {number}"),
            days: "30".to_owned(),
            extra: Extra::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wa_domain::StoryCalendar;

    use super::{Form, twelve};

    #[test]
    fn a_calendar_comes_back_from_its_form_with_unknown_keys() {
        let stored = json!({"months": [{"name": "Thaw", "days": 30, "later": 1}],
            "weekdays": ["Moonday", "Tideday"], "first_year": -3, "year_format": "AT", "later": 2});
        let calendar: StoryCalendar = serde_json::from_value(stored).unwrap();
        let form = Form::of(&calendar);
        assert_eq!(form.weekdays, "Moonday, Tideday");
        assert_eq!(form.calendar(&calendar), Ok(calendar.clone()));
        let mut grown = form;
        grown.months.extend(twelve());
        let made = grown.calendar(&calendar).unwrap();
        assert_eq!(made.months.len(), 13);
        assert_eq!(made.extra, calendar.extra, "kept");
    }

    #[test]
    fn mistakes_are_named() {
        let mut form = Form::of(&StoryCalendar::default());
        form.first_year = "soon".to_owned();
        form.calendar(&StoryCalendar::default()).unwrap_err();
        form.first_year = String::new();
        form.months = twelve();
        form.months[3].days = "0".to_owned();
        form.calendar(&StoryCalendar::default()).unwrap_err();
        form.months[3].days = String::new();
        form.calendar(&StoryCalendar::default()).unwrap_err();
    }
}
